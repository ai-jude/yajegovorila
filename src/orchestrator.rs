//! The processing pipeline: scan -> decode -> VAD -> LID -> ASR -> .txt.

use crate::asr::Recognizer;
use crate::detect::Detector;
use crate::error::Result;
use crate::fetch::ensure_model;
use crate::models::{builtin_manifest, Manifest, PARA_FILE, TINYLID_FILE, VAD_FILE};
use crate::state::{Store, STATUS_DONE, STATUS_ERROR, STATUS_NO_LANG, STATUS_NO_VOICE};
use crate::text::words_to_utterance;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const AUDIO_EXTS: &[&str] = &["wav", "mp3", "m4a", "aac", "flac", "ogg", "oga", "opus"];

pub struct Options {
    pub input_dirs: Vec<PathBuf>,
    pub output_dir: PathBuf,
    pub models_dir: PathBuf,
    pub state_path: PathBuf,
    pub beam: u32,
    pub threads: u32,
    pub min_speech_secs: f32,
}

#[derive(Default, Debug)]
pub struct Stats {
    pub total: usize,
    pub done: usize,
    pub skipped: usize,
    pub errors: usize,
}

enum Outcome {
    Done { lang: String, out: PathBuf },
    Skipped(&'static str),
}

pub struct Orchestrator {
    opts: Options,
    store: Store,
    detector: Detector,
    vad_bytes: Vec<u8>,
    para_bytes: Option<Vec<u8>>,
    recognizers: HashMap<String, Recognizer>,
    manifest: Manifest,
}

impl Orchestrator {
    pub fn new(opts: Options) -> Result<Self> {
        let vad_bytes = ensure_model(&opts.models_dir, VAD_FILE)?;
        let lid_bytes = ensure_model(&opts.models_dir, TINYLID_FILE)?;
        // tinypar is optional; continue without paragraphing if unavailable.
        let para_bytes = ensure_model(&opts.models_dir, PARA_FILE).ok();
        let detector = Detector::load(&lid_bytes, &vad_bytes)?;
        let store = Store::open(&opts.state_path)?;
        let manifest = builtin_manifest();
        Ok(Self {
            opts,
            store,
            detector,
            vad_bytes,
            para_bytes,
            recognizers: HashMap::new(),
            manifest,
        })
    }

    pub fn run(&mut self) -> Result<Stats> {
        let mut stats = Stats::default();
        let dirs: Vec<PathBuf> = self.opts.input_dirs.clone();
        for dir in &dirs {
            self.scan_dir(dir, &mut stats)?;
        }
        Ok(stats)
    }

    fn scan_dir(&mut self, dir: &Path, stats: &mut Stats) -> Result<()> {
        for entry in walkdir::WalkDir::new(dir) {
            let entry = entry?;
            if !entry.file_type().is_file() {
                continue;
            }
            let path = entry.path();
            let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
                continue;
            };
            if !AUDIO_EXTS.contains(&ext.to_ascii_lowercase().as_str()) {
                continue;
            }
            stats.total += 1;
            match self.process_file(path) {
                Ok(Outcome::Done { lang, out }) => {
                    stats.done += 1;
                    println!("OK   [{lang}] {} -> {}", path.display(), out.display());
                }
                Ok(Outcome::Skipped(reason)) => {
                    stats.skipped += 1;
                    println!("SKIP [{reason}] {}", path.display());
                }
                Err(e) => {
                    stats.errors += 1;
                    eprintln!("ERR  {}: {e}", path.display());
                    let key = path.to_string_lossy().into_owned();
                    let fp = fingerprint(path);
                    let _ = self.store.upsert(&key, &fp, STATUS_ERROR, None, None, Some(&e.to_string()));
                }
            }
        }
        Ok(())
    }

    fn process_file(&mut self, path: &Path) -> Result<Outcome> {
        let key = path.to_string_lossy().into_owned();
        let fp = fingerprint(path);
        if self.store.is_processed(&key, &fp)? {
            return Ok(Outcome::Skipped("already done"));
        }

        let pcm = crate::audio::decode_file(path)?;

        if !self.detector.has_voice(&pcm, self.opts.min_speech_secs)? {
            self.store.upsert(&key, &fp, STATUS_NO_VOICE, None, None, None)?;
            return Ok(Outcome::Skipped("no voice"));
        }

        let Some(lang) = self.detector.detect_language(&pcm)? else {
            self.store.upsert(&key, &fp, STATUS_NO_LANG, None, None, None)?;
            return Ok(Outcome::Skipped("no language"));
        };

        let Some(model_file) = self.manifest.model_for(&lang).map(|s| s.to_string()) else {
            self.store
                .upsert(&key, &fp, STATUS_NO_LANG, Some(&lang), None, None)?;
            return Ok(Outcome::Skipped("unsupported language"));
        };

        let beam = self.opts.beam;
        let recognizer = self.recognizer_for(&model_file)?;
        let words = recognizer.transcribe(&pcm, &lang, beam, |_| {})?;
        let text = words_to_utterance(&words, 1).text;

        let out = self.output_path(path)?;
        std::fs::write(&out, format!("{text}\n"))?;
        self.store.upsert(
            &key,
            &fp,
            STATUS_DONE,
            Some(&lang),
            Some(&out.to_string_lossy()),
            None,
        )?;
        Ok(Outcome::Done { lang, out })
    }

    fn recognizer_for(&mut self, model_file: &str) -> Result<&Recognizer> {
        if !self.recognizers.contains_key(model_file) {
            let model_bytes = ensure_model(&self.opts.models_dir, model_file)?;
            let recognizer = Recognizer::load(
                &model_bytes,
                &self.vad_bytes,
                self.para_bytes.as_deref(),
                self.opts.threads,
            )?;
            self.recognizers.insert(model_file.to_string(), recognizer);
        }
        Ok(self.recognizers.get(model_file).expect("just inserted"))
    }

    fn output_path(&self, source: &Path) -> Result<PathBuf> {
        std::fs::create_dir_all(&self.opts.output_dir)?;
        let stem = source
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let mut out = self.opts.output_dir.join(format!("{stem}.txt"));
        let mut i = 1;
        while out.exists() {
            out = self.opts.output_dir.join(format!("{stem}.{i}.txt"));
            i += 1;
        }
        Ok(out)
    }
}

fn fingerprint(path: &Path) -> String {
    match std::fs::metadata(path) {
        Ok(m) => {
            let mtime = m
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_nanos())
                .unwrap_or(0);
            format!("{}:{}", m.len(), mtime)
        }
        Err(_) => String::new(),
    }
}

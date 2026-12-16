#![cfg(feature = "native")]

//! Golden tests: transcribe `testdata/golden/<name>.<ext>` and compare the
//! normalized text against `testdata/golden/<name>.expected.txt`.
//!
//! When an `.expected.txt` is missing, the test prints the transcript with a
//! `GOLDEN_CAPTURE` marker (so a baseline can be recorded) instead of failing.
//! Stage 1 fixtures are Russian-language (the transcription is pinned to `ru`
//! / the `en-ru-uk` model).

use std::path::{Path, PathBuf};

const AUDIO_EXTS: &[&str] = &["wav", "mp3", "m4a", "aac", "flac", "ogg", "oga", "opus"];

fn models_dir() -> Option<PathBuf> {
    if let Ok(d) = std::env::var("TRANSCRIBER_MODELS_DIR") {
        return Some(d.into());
    }
    let local = std::env::current_dir().ok()?.join("models_cache");
    local.exists().then_some(local)
}

fn golden_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("testdata/golden")
}

fn is_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|e| AUDIO_EXTS.contains(&e.to_ascii_lowercase().as_str()))
        .unwrap_or(false)
}

/// Collapse runs of whitespace and trim.
fn normalize(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn golden_transcripts_match() {
    let Some(models) = models_dir() else {
        eprintln!("skipping golden: no models dir (set TRANSCRIBER_MODELS_DIR)");
        return;
    };
    let dir = golden_dir();
    if !dir.exists() {
        eprintln!("skipping golden: no testdata/golden fixtures");
        return;
    }

    let vad = transcriber_core::fetch::ensure_model(&models, transcriber_core::models::VAD_FILE).unwrap();
    let model = transcriber_core::fetch::ensure_model(&models, "en-ru-uk.tzf.gz").unwrap();
    let recognizer = transcriber_core::asr::Recognizer::load(&model, &vad, None, 1).unwrap();

    let mut checked = 0usize;
    let mut captured = 0usize;
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if !is_audio(&path) {
            continue;
        }
        let pcm = transcriber_core::audio::decode_file(&path).unwrap();
        let words = recognizer.transcribe(&pcm, "ru", 1, |_| {}).unwrap();
        let got = normalize(&transcriber_core::text::join_words(&words));

        let expected_path = path.with_extension("expected.txt");
        if expected_path.exists() {
            let expected = std::fs::read_to_string(&expected_path).unwrap();
            assert_eq!(got, normalize(&expected), "golden mismatch for {}", path.display());
            checked += 1;
        } else {
            eprintln!(
                "GOLDEN_CAPTURE {} => {}",
                path.file_name().unwrap_or_default().to_string_lossy(),
                got
            );
            captured += 1;
        }
    }
    eprintln!("golden: {checked} checked, {captured} captured (no expected.txt)");
}

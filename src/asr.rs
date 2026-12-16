//! File transcription via tinyasr's full-context pass.

use crate::error::{Error, Result};
use crate::ffi::{TinyasrFile, TinyasrModels};
use crate::text::Word;

pub struct Recognizer {
    models: TinyasrModels,
}

impl Recognizer {
    pub fn load(model: &[u8], vad: &[u8], para: Option<&[u8]>, threads: u32) -> Result<Self> {
        let models = TinyasrModels::load(model, vad)?;
        if let Some(p) = para {
            if !p.is_empty() {
                models.set_para(p)?;
            }
        }
        models.set_threads(threads);
        Ok(Self { models })
    }

    /// The model's language codes, as named by the file itself.
    pub fn languages(&self) -> Vec<String> {
        self.models.languages()
    }

    /// Transcribe 16 kHz mono f32 audio into timed words, reporting progress.
    pub fn transcribe<F: FnMut(f32)>(
        &self,
        pcm: &[f32],
        langs: &str,
        beam: u32,
        mut on_progress: F,
    ) -> Result<Vec<Word>> {
        let file = TinyasrFile::new(&self.models, pcm, langs, beam)?;
        let mut words: Vec<Word> = Vec::new();
        while let Some(json) = file.next() {
            let mut batch: Vec<Word> = serde_json::from_str(&json)
                .map_err(|e| Error::Native(format!("bad word JSON from tinyasr: {e}")))?;
            words.append(&mut batch);
            on_progress(file.progress());
        }
        Ok(words)
    }
}

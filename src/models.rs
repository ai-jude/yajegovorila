//! Model manifest: language code -> model file, and the special support files.

use serde::Deserialize;

/// Support files that every transcription needs regardless of language.
pub const TINYLID_FILE: &str = "tinylid.bin.gz";
pub const VAD_FILE: &str = "silero_vad.onnx.gz";
pub const PARA_FILE: &str = "tinypar.tpar.gz";

#[derive(Debug, Clone, Deserialize)]
pub struct ModelEntry {
    pub file: String,
    pub languages: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Manifest {
    pub models: Vec<ModelEntry>,
}

impl Manifest {
    pub fn parse(json: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(json)
    }

    /// First model that lists `lang` (case-insensitive). Stage 1 uses first-match;
    /// a later stage adds quality/superseded routing (plan spec §3.3).
    pub fn model_for(&self, lang: &str) -> Option<&str> {
        self.models
            .iter()
            .find(|m| m.languages.iter().any(|c| c.eq_ignore_ascii_case(lang)))
            .map(|m| m.file.as_str())
    }

    pub fn files(&self) -> impl Iterator<Item = &str> {
        self.models.iter().map(|m| m.file.as_str())
    }
}

/// The manifest shipped with the crate (generated from tinyasr's `models/` directory).
pub fn builtin_manifest() -> Manifest {
    let json = include_str!("../models/manifest.json");
    Manifest::parse(json).expect("builtin manifest must be valid JSON")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_manifest_parses() {
        assert!(!builtin_manifest().models.is_empty());
    }

    #[test]
    fn routes_russian_to_en_ru_uk() {
        assert_eq!(builtin_manifest().model_for("ru"), Some("en-ru-uk.tzf.gz"));
    }

    #[test]
    fn routes_ukrainian_to_en_ru_uk() {
        assert_eq!(builtin_manifest().model_for("uk"), Some("en-ru-uk.tzf.gz"));
    }

    #[test]
    fn routes_english_to_first_listed_model() {
        // First-match (alphabetical order in the manifest). A later stage will
        // prefer a model that is already downloaded / higher quality.
        assert_eq!(builtin_manifest().model_for("en"), Some("en-es-it-pt.tzf.gz"));
    }

    #[test]
    fn routes_unknown_language_to_none() {
        assert_eq!(builtin_manifest().model_for("zz"), None);
    }

    #[test]
    fn special_files_are_stable() {
        assert_eq!(TINYLID_FILE, "tinylid.bin.gz");
        assert_eq!(VAD_FILE, "silero_vad.onnx.gz");
        assert_eq!(PARA_FILE, "tinypar.tpar.gz");
    }
}

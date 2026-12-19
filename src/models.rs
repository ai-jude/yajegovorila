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

/// SHA-256 of the gzipped model files as served from the tinyasr repo.
/// `scripts/gen_checksums.py` regenerates this. Verification is optional: files
/// not listed here (e.g. on-demand languages) are still usable, they just aren't
/// integrity-checked yet.
pub const CHECKSUMS: &[(&str, &str)] = &[
    (
        "en-ru-uk.tzf.gz",
        "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53",
    ),
    (
        "silero_vad.onnx.gz",
        "4f4fd094f7d05a852d037c5c190c91fd2c0b87047f4f788da63ad7322e7fbc13",
    ),
    (
        "tinylid.bin.gz",
        "3c5a84e8ef21c8245f07a9fe1f3ea2c0bf1366b2a2db7ecc26668d491ecf8e79",
    ),
    (
        "tinypar.tpar.gz",
        "e8b35212b43fd673de7fd86ced813fe44a2b126132a52b1c394d227e04917f4c",
    ),
];

/// The expected SHA-256 for a model file, if one is known.
pub fn checksum_for(file: &str) -> Option<&'static str> {
    CHECKSUMS
        .iter()
        .find(|(f, _)| *f == file)
        .map(|(_, c)| *c)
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

    #[test]
    fn checksums_cover_core_files() {
        assert_eq!(
            checksum_for("en-ru-uk.tzf.gz"),
            Some("5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53")
        );
        // Not yet checksummed (on-demand languages) -> None.
        assert_eq!(checksum_for("fr-de.tzf.gz"), None);
        assert_eq!(checksum_for("unknown.tzf.gz"), None);
    }

    #[test]
    fn all_checksums_are_64_hex() {
        assert!(!CHECKSUMS.is_empty());
        for (file, c) in CHECKSUMS {
            assert_eq!(c.len(), 64, "{file} checksum length");
            assert!(c.chars().all(|ch| ch.is_ascii_hexdigit()), "{file} checksum not hex");
        }
    }
}

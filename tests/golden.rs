#![cfg(feature = "native")]

//! Golden tests: transcribe `testdata/golden/<name>.wav` and compare the
//! normalized text against `testdata/golden/<name>.expected.txt`.
//!
//! Fixtures must be recorded speech (not synthetic tones). Stage 1 fixtures are
//! Russian-language (the transcription is pinned to `ru` / the preinstalled
//! `en-ru-uk` model). Tests skip silently when there are no fixtures or models.

use std::path::{Path, PathBuf};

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

/// Collapse runs of whitespace and trim: the comparison is insensitive to
/// line/space formatting, but punctuation and wording must still match.
fn normalize(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[test]
fn golden_transcripts_match() {
    let Some(models) = models_dir() else {
        eprintln!("skipping golden: no models dir");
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
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("wav") {
            continue;
        }
        let expected_path = path.with_extension("expected.txt");
        if !expected_path.exists() {
            continue;
        }

        let expected = std::fs::read_to_string(&expected_path).unwrap();
        let pcm = transcriber_core::audio::decode_file(&path).unwrap();
        let words = recognizer.transcribe(&pcm, "ru", 1, |_| {}).unwrap();
        let got = normalize(&transcriber_core::text::join_words(&words));
        let want = normalize(&expected);

        assert_eq!(got, want, "golden mismatch for {}", path.display());
        checked += 1;
    }
    eprintln!("golden: checked {checked} fixture(s)");
}

#![cfg(feature = "native")]

//! Integration tests that require the native tinyasr/tinylid library.
//! Run with: `cargo test --features native`
//!
//! Set `TRANSCRIBER_MODELS_DIR` to a directory with downloaded models (or place
//! them in `./models_cache`) to exercise the load + transcribe path; otherwise
//! those tests skip. The version test always runs and verifies FFI linkage.

use std::path::PathBuf;

fn models_dir() -> Option<PathBuf> {
    if let Ok(d) = std::env::var("TRANSCRIBER_MODELS_DIR") {
        return Some(d.into());
    }
    let local = std::env::current_dir().ok()?.join("models_cache");
    local.exists().then_some(local)
}

#[test]
fn ffi_reports_library_version() {
    // Raw FFI symbol is unsafe to call; verifying it returns > 0 proves linkage.
    let v = unsafe { transcriber_core::ffi::tinyasr_version() };
    assert!(v > 0, "tinyasr_version() returned 0 — native linkage is broken");
}

#[test]
fn load_and_transcribe_smoke() {
    let Some(dir) = models_dir() else {
        eprintln!("skipping: no models (set TRANSCRIBER_MODELS_DIR or run scripts/fetch_models.ps1)");
        return;
    };

    let vad = transcriber_core::fetch::ensure_model(&dir, transcriber_core::models::VAD_FILE).unwrap();
    let model = transcriber_core::fetch::ensure_model(&dir, "en-ru-uk.tzf.gz").unwrap();

    let recognizer = transcriber_core::asr::Recognizer::load(&model, &vad, None, 1).unwrap();
    assert!(!recognizer.languages().is_empty(), "model should name its languages");

    // 1 s of 16 kHz silence: the file API must return Ok (possibly zero words), not crash.
    let silence = vec![0.0f32; 16_000];
    let words = recognizer.transcribe(&silence, "ru", 1, |_| {}).unwrap();
    let _ = words;
}

#[test]
fn detector_loads_and_reports_no_voice_on_silence() {
    let Some(dir) = models_dir() else {
        eprintln!("skipping: no models");
        return;
    };

    let vad = transcriber_core::fetch::ensure_model(&dir, transcriber_core::models::VAD_FILE).unwrap();
    let lid = transcriber_core::fetch::ensure_model(&dir, transcriber_core::models::TINYLID_FILE).unwrap();
    let detector = transcriber_core::detect::Detector::load(&lid, &vad).unwrap();

    let silence = vec![0.0f32; 16_000];
    assert!(!detector.has_voice(&silence, 3.0).unwrap(), "silence must have no voice");
}

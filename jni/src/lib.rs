//! JNI bindings for the Android app (`ai.jude.yajegovorila`).
//!
//! Exposes a minimal surface: transcribe one audio file given the models
//! directory and the audio path. Loaded on Android via
//! `System.loadLibrary("transcriber_jni")`.

use jni::objects::{JClass, JString};
use jni::sys::jstring;
use jni::JNIEnv;
use std::path::Path;

use transcriber_core::{asr, audio, detect, fetch, models, text};

/// Transcribe a single audio file: decode -> VAD -> language ID -> ASR -> text.
/// Returns the transcript, or an empty string when there is no voice, no
/// recognized language, or any error (the caller distinguishes empty).
fn transcribe_path(models_dir: &Path, audio_path: &Path) -> String {
    (|| -> transcriber_core::Result<String> {
        let vad = fetch::ensure_model(models_dir, models::VAD_FILE)?;
        let lid = fetch::ensure_model(models_dir, models::TINYLID_FILE)?;
        let detector = detect::Detector::load(&lid, &vad)?;

        let pcm = audio::decode_file(audio_path)?;
        if !detector.has_voice(&pcm, 3.0)? {
            return Ok(String::new());
        }
        let Some(lang) = detector.detect_language(&pcm)? else {
            return Ok(String::new());
        };

        let manifest = models::builtin_manifest();
        let Some(model_file) = manifest.model_for(&lang) else {
            return Ok(String::new());
        };

        let model = fetch::ensure_model(models_dir, model_file)?;
        let recognizer = asr::Recognizer::load(&model, &vad, None, 1)?;
        let words = recognizer.transcribe(&pcm, &lang, 1, |_| {})?;
        Ok(text::join_words(&words))
    })()
    .unwrap_or_default()
}

fn jstring_from(env: &mut JNIEnv, s: String) -> jstring {
    match env.new_string(s) {
        Ok(js) => js.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}

/// `NativeBridge.transcribe(modelsDir: String, audioPath: String): String?`
#[no_mangle]
pub extern "system" fn Java_ai_jude_yajegovorila_NativeBridge_transcribe<'local>(
    mut env: JNIEnv<'local>,
    _class: JClass<'local>,
    models_dir: JString<'local>,
    audio_path: JString<'local>,
) -> jstring {
    let models_dir: String = match env.get_string(&models_dir) {
        Ok(s) => s.to_string_lossy().into_owned(),
        Err(_) => return std::ptr::null_mut(),
    };
    let audio_path: String = match env.get_string(&audio_path) {
        Ok(s) => s.to_string_lossy().into_owned(),
        Err(_) => return std::ptr::null_mut(),
    };

    let text = transcribe_path(Path::new(&models_dir), Path::new(&audio_path));
    jstring_from(&mut env, text)
}

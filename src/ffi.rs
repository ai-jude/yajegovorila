//! Raw FFI bindings to tinyasr/tinylid (one static library) and safe RAII wrappers.

#![allow(non_camel_case_types)]

use crate::error::{Error, Result};
use std::ffi::{c_char, c_float, c_int};
use std::ptr;

pub type tinyasr_models = std::ffi::c_void;
pub type tinyasr_session = std::ffi::c_void;
pub type tinyasr_file = std::ffi::c_void;
pub type TinylidModel = std::ffi::c_void;

extern "C" {
    pub fn tinyasr_version() -> u32;
    pub fn tinyasr_load(
        asr: *const u8,
        asr_len: usize,
        vad: *const u8,
        vad_len: usize,
        err: *mut c_char,
        err_len: usize,
    ) -> *mut tinyasr_models;
    pub fn tinyasr_set_para(
        m: *mut tinyasr_models,
        para: *const u8,
        para_len: usize,
        err: *mut c_char,
        err_len: usize,
    ) -> c_int;
    pub fn tinyasr_free(m: *mut tinyasr_models);
    pub fn tinyasr_chunk_ms(m: *const tinyasr_models) -> u32;
    pub fn tinyasr_lang_count(m: *const tinyasr_models) -> u32;
    pub fn tinyasr_lang(m: *const tinyasr_models, i: u32) -> *const c_char;
    pub fn tinyasr_set_threads(m: *mut tinyasr_models, threads: u32);
    pub fn tinyasr_file_new(
        m: *const tinyasr_models,
        pcm: *const c_float,
        n: usize,
        langs: *const c_char,
        beam: u32,
    ) -> *mut tinyasr_file;
    pub fn tinyasr_file_lang(f: *const tinyasr_file) -> *const c_char;
    pub fn tinyasr_file_next(f: *mut tinyasr_file) -> *const c_char;
    pub fn tinyasr_file_progress(f: *const tinyasr_file) -> c_float;
    pub fn tinyasr_file_free(f: *mut tinyasr_file);

    pub fn tinylid_load(model: *const u8, len: usize) -> *mut TinylidModel;
    pub fn tinylid_free(m: *mut TinylidModel);
    pub fn tinylid_num_languages(m: *const TinylidModel) -> u32;
    pub fn tinylid_language(m: *const TinylidModel, i: u32) -> *const c_char;
    pub fn tinylid_predict(
        m: *const TinylidModel,
        audio: *const c_float,
        n: usize,
        sample_rate: u32,
        exact: c_int,
        probs: *mut c_float,
    ) -> c_int;
    pub fn tinylid_set_threads(m: *mut TinylidModel, threads: u32);
    pub fn tinylid_set_vad(m: *mut TinylidModel, vad: *const u8, len: usize) -> c_int;
    pub fn tinylid_speech(m: *const TinylidModel, audio: *const c_float, n: usize, out: *mut c_float) -> i64;
}

fn cstr_to_string(p: *const c_char) -> String {
    if p.is_null() {
        String::new()
    } else {
        unsafe { std::ffi::CStr::from_ptr(p) }
            .to_string_lossy()
            .into_owned()
    }
}

fn error_from_buf(buf: &[u8], what: &str) -> Error {
    let msg = String::from_utf8_lossy(buf)
        .trim_end_matches('\0')
        .trim()
        .to_string();
    if msg.is_empty() {
        Error::Model(what.to_string())
    } else {
        Error::Model(format!("{what}: {msg}"))
    }
}

/// A loaded recognizer model (+ Silero VAD), able to serve file transcriptions.
pub struct TinyasrModels(*mut tinyasr_models);
unsafe impl Send for TinyasrModels {}

impl TinyasrModels {
    pub fn load(model: &[u8], vad: &[u8]) -> Result<Self> {
        let mut err = vec![0u8; 1024];
        let p = unsafe {
            tinyasr_load(
                model.as_ptr(),
                model.len(),
                vad.as_ptr(),
                vad.len(),
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        if p.is_null() {
            return Err(error_from_buf(&err, "tinyasr_load failed"));
        }
        Ok(Self(p))
    }

    pub fn set_para(&self, para: &[u8]) -> Result<()> {
        let mut err = vec![0u8; 1024];
        let r = unsafe {
            tinyasr_set_para(
                self.0,
                para.as_ptr(),
                para.len(),
                err.as_mut_ptr() as *mut c_char,
                err.len(),
            )
        };
        if r == 0 {
            return Err(error_from_buf(&err, "tinyasr_set_para failed"));
        }
        Ok(())
    }

    pub fn set_threads(&self, threads: u32) {
        unsafe { tinyasr_set_threads(self.0, threads) }
    }

    pub fn languages(&self) -> Vec<String> {
        let n = unsafe { tinyasr_lang_count(self.0) };
        (0..n)
            .map(|i| cstr_to_string(unsafe { tinyasr_lang(self.0, i) }))
            .collect()
    }

    pub(crate) fn raw(&self) -> *mut tinyasr_models {
        self.0
    }
}

impl Drop for TinyasrModels {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { tinyasr_free(self.0) }
        }
    }
}

/// A whole-file transcription session (full-context pass, piece by piece).
pub struct TinyasrFile(*mut tinyasr_file);

impl TinyasrFile {
    pub fn new(m: &TinyasrModels, pcm: &[f32], langs: &str, beam: u32) -> Result<Self> {
        let c_langs = if langs.is_empty() {
            None
        } else {
            Some(std::ffi::CString::new(langs).map_err(|_| Error::Native("langs contains NUL".into()))?)
        };
        let langs_ptr = c_langs.as_ref().map_or(ptr::null(), |c| c.as_ptr());
        let p = unsafe { tinyasr_file_new(m.raw(), pcm.as_ptr(), pcm.len(), langs_ptr, beam) };
        if p.is_null() {
            return Err(Error::Native("tinyasr_file_new returned NULL".into()));
        }
        Ok(Self(p))
    }

    /// Next piece as a JSON array of `{"text","start","end"}` words, or None at the end.
    pub fn next(&self) -> Option<String> {
        let p = unsafe { tinyasr_file_next(self.0) };
        if p.is_null() {
            None
        } else {
            Some(cstr_to_string(p))
        }
    }

    pub fn progress(&self) -> f32 {
        unsafe { tinyasr_file_progress(self.0) }
    }
}

impl Drop for TinyasrFile {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { tinyasr_file_free(self.0) }
        }
    }
}

/// A loaded tinylid language-identification model (immutable; shareable).
pub struct Tinylid(*mut TinylidModel);
unsafe impl Send for Tinylid {}
unsafe impl Sync for Tinylid {}

impl Tinylid {
    pub fn load(model: &[u8]) -> Result<Self> {
        let p = unsafe { tinylid_load(model.as_ptr(), model.len()) };
        if p.is_null() {
            return Err(Error::Model("tinylid_load failed".into()));
        }
        Ok(Self(p))
    }

    pub fn set_vad(&self, vad: &[u8]) -> Result<()> {
        let r = unsafe { tinylid_set_vad(self.0, vad.as_ptr(), vad.len()) };
        if r != 0 {
            return Err(Error::Model("tinylid_set_vad failed".into()));
        }
        Ok(())
    }

    pub fn set_threads(&self, threads: u32) {
        unsafe { tinylid_set_threads(self.0, threads) }
    }

    pub fn num_languages(&self) -> u32 {
        unsafe { tinylid_num_languages(self.0) }
    }

    pub fn language(&self, i: u32) -> String {
        cstr_to_string(unsafe { tinylid_language(self.0, i) })
    }

    pub fn predict(&self, audio: &[f32], sample_rate: u32) -> Result<Vec<f32>> {
        let n = self.num_languages() as usize;
        let mut probs = vec![0f32; n];
        let r = unsafe {
            tinylid_predict(
                self.0,
                audio.as_ptr(),
                audio.len(),
                sample_rate,
                0,
                probs.as_mut_ptr(),
            )
        };
        if r != 0 {
            return Err(Error::Native("tinylid_predict failed".into()));
        }
        Ok(probs)
    }

    /// Number of speech samples found by Silero VAD (requires `set_vad` first).
    pub fn speech(&self, audio: &[f32]) -> Result<i64> {
        let mut out = vec![0f32; audio.len()];
        let r = unsafe { tinylid_speech(self.0, audio.as_ptr(), audio.len(), out.as_mut_ptr()) };
        if r < 0 {
            return Err(Error::Native(
                "tinylid_speech failed (VAD not set?)".into(),
            ));
        }
        Ok(r)
    }
}

impl Drop for Tinylid {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { tinylid_free(self.0) }
        }
    }
}

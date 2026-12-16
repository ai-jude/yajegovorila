//! Core of the on-device transcription app (Stage 1: Windows CLI).
//!
//! Pure-logic modules (`text`, `models`, `audio`, `state`) always compile and are
//! unit-tested without the native library. FFI-backed modules are gated behind the
//! `native` cargo feature, which links the prebuilt tinyasr/tinylid static library.

pub mod audio;
pub mod error;
pub mod fetch;
pub mod models;
pub mod state;
pub mod text;

#[cfg(feature = "native")]
pub mod asr;
#[cfg(feature = "native")]
pub mod detect;
#[cfg(feature = "native")]
pub mod ffi;
#[cfg(feature = "native")]
pub mod orchestrator;

pub use error::{Error, Result};

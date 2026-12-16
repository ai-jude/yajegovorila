//! Voice activity detection and spoken language identification (tinylid + Silero VAD).

use crate::error::Result;
use crate::ffi::Tinylid;

pub struct Detector {
    lid: Tinylid,
}

impl Detector {
    /// Load the language-ID model and attach Silero VAD (for speech-only cutting).
    pub fn load(lid_model: &[u8], vad: &[u8]) -> Result<Self> {
        let lid = Tinylid::load(lid_model)?;
        lid.set_vad(vad)?;
        Ok(Self { lid })
    }

    /// Whether the audio contains at least `min_speech_secs` of speech.
    pub fn has_voice(&self, pcm: &[f32], min_speech_secs: f32) -> Result<bool> {
        let speech_samples = self.lid.speech(pcm)?;
        Ok(speech_samples as f32 / 16_000.0 >= min_speech_secs)
    }

    /// Top language code, or None when `nospeech`/`other` wins.
    pub fn detect_language(&self, pcm: &[f32]) -> Result<Option<String>> {
        let probs = self.lid.predict(pcm, 16_000)?;
        let n = self.lid.num_languages();
        let mut best: Option<String> = None;
        let mut best_p = f32::NEG_INFINITY;
        for i in 0..n {
            let p = probs[i as usize];
            if p > best_p {
                best_p = p;
                best = Some(self.lid.language(i));
            }
        }
        Ok(best.filter(|l| l != "nospeech" && l != "other"))
    }
}

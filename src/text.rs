//! Assembly of recognized text from timed word units.
//!
//! tinyasr emits words as timed units (`text`, `start`, `end`, `join`). The `join`
//! flag means "no space before this unit": it attaches to the previous unit, which
//! is how Chinese characters, Khmer syllables and trailing punctuation come out.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Word {
    pub text: String,
    pub start: f32,
    pub end: f32,
    #[serde(default)]
    pub join: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Utterance {
    pub speaker: u32,
    pub text: String,
}

/// Join timed units into readable text: a space goes before a unit unless its
/// `join` flag is set.
pub fn join_words(words: &[Word]) -> String {
    let mut out = String::new();
    for w in words {
        if !out.is_empty() && !w.join {
            out.push(' ');
        }
        out.push_str(&w.text);
    }
    out
}

/// Stage 1: the whole recording is one speaker. The diarization stage (plan §7)
/// replaces this with per-speaker segmentation driven by word timings.
pub fn words_to_utterance(words: &[Word], speaker: u32) -> Utterance {
    Utterance {
        speaker,
        text: join_words(words),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn w(text: &str, join: bool) -> Word {
        Word {
            text: text.into(),
            start: 0.0,
            end: 0.0,
            join,
        }
    }

    #[test]
    fn joins_with_spaces_by_default() {
        let words = [w("Hello,", false), w("world.", false)];
        assert_eq!(join_words(&words), "Hello, world.");
    }

    #[test]
    fn join_flag_suppresses_space_before() {
        let words = [w("Привет,", false), w("мир", false), w("!", true)];
        assert_eq!(join_words(&words), "Привет, мир!");
    }

    #[test]
    fn chinese_char_units_have_no_spaces() {
        let words = [w("你", true), w("好", true), w("世", true), w("界", true)];
        assert_eq!(join_words(&words), "你好世界");
    }

    #[test]
    fn empty_input_is_empty() {
        assert_eq!(join_words(&[]), "");
    }

    #[test]
    fn utterance_keeps_single_speaker_stage1() {
        let u = words_to_utterance(&[w("a", false), w("b", false)], 1);
        assert_eq!(u.speaker, 1);
        assert_eq!(u.text, "a b");
    }
}

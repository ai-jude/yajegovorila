//! Audio decoding and resampling to the format tinyasr expects:
//! mono float PCM, 16 kHz, values in [-1, 1].

use crate::error::{Error, Result};
use std::path::Path;

/// Resample mono f32 audio to 16 kHz.
///
/// 48 kHz -> 16 kHz uses a box filter (average every 3 samples), which is enough
/// because speech energy is far below 8 kHz. Other rates use linear interpolation.
pub fn resample_to_16k(samples: &[f32], from_rate: u32) -> Vec<f32> {
    if samples.is_empty() || from_rate == 0 {
        return Vec::new();
    }
    if from_rate == 16_000 {
        return samples.to_vec();
    }
    if from_rate == 48_000 {
        return box_filter_3(samples);
    }

    let ratio = from_rate as f64 / 16_000.0;
    let out_len = ((samples.len() as f64 / ratio).round()) as usize;
    let mut out = Vec::with_capacity(out_len);
    let n = samples.len();
    for i in 0..out_len {
        let src = i as f64 * ratio;
        let i0 = src.floor() as usize;
        let i1 = (i0 + 1).min(n.saturating_sub(1));
        let frac = (src - i0 as f64) as f32;
        let s0 = samples[i0.min(n.saturating_sub(1))];
        let s1 = samples[i1];
        out.push(s0 + (s1 - s0) * frac);
    }
    out
}

/// Box filter: average every 3 samples (48 kHz -> 16 kHz, factor 3).
fn box_filter_3(s: &[f32]) -> Vec<f32> {
    s.chunks(3)
        .map(|c| {
            let n = c.len() as f32;
            c.iter().sum::<f32>() / n
        })
        .collect()
}

/// Decode an audio file (WAV, MP3, M4A/AAC, FLAC, Ogg/Vorbis) to 16 kHz mono f32.
pub fn decode_file(path: &Path) -> Result<Vec<f32>> {
    let file = std::fs::File::open(path)?;
    let mss = symphonia::core::io::MediaSourceStream::new(Box::new(file), Default::default());
    let hint = symphonia::core::probe::Hint::new();
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &symphonia::core::formats::FormatOptions::default(),
            &symphonia::core::meta::MetadataOptions::default(),
        )
        .map_err(|e| Error::Audio(format!("cannot probe {}: {e}", path.display())))?;

    let mut format = probed.format;
    let track = format
        .default_track()
        .ok_or_else(|| Error::Audio("no default track".into()))?;
    let track_id = track.id;
    let params = track.codec_params.clone();
    let sample_rate = params
        .sample_rate
        .ok_or_else(|| Error::Audio("unknown sample rate".into()))?;

    let mut decoder = symphonia::default::get_codecs()
        .make(&params, &symphonia::core::codecs::DecoderOptions::default())
        .map_err(|e| Error::Audio(format!("cannot make decoder: {e}")))?;

    let mut mono: Vec<f32> = Vec::new();
    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(symphonia::core::errors::Error::IoError(ref e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break
            }
            Err(symphonia::core::errors::Error::ResetRequired) => break,
            Err(e) => return Err(Error::Audio(format!("decode error: {e}"))),
        };
        if packet.track_id() != track_id {
            continue;
        }

        let decoded = match decoder.decode(&packet) {
            Ok(d) => d,
            Err(symphonia::core::errors::Error::DecodeError(_)) => continue,
            Err(symphonia::core::errors::Error::IoError(ref e))
                if e.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break
            }
            Err(e) => return Err(Error::Audio(format!("decode error: {e}"))),
        };

        let channels = decoded.spec().channels.count();
        let mut sample_buf =
            symphonia::core::audio::SampleBuffer::<f32>::new(decoded.capacity() as u64, *decoded.spec());
        sample_buf.copy_interleaved_ref(&decoded);
        let interleaved: &[f32] = sample_buf.samples();

        let frames = interleaved.len() / channels.max(1);
        let start = mono.len();
        mono.resize(start + frames, 0.0);
        for f in 0..frames {
            let mut sum = 0.0;
            for ch in 0..channels {
                sum += interleaved[f * channels + ch];
            }
            mono[start + f] = sum / channels as f32;
        }
    }

    Ok(resample_to_16k(&mono, sample_rate))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resample_identity_at_16k() {
        let v = vec![0.5, -0.25, 1.0];
        assert_eq!(resample_to_16k(&v, 16_000), v);
    }

    #[test]
    fn resample_48k_decimates_by_3() {
        let v: Vec<f32> = (0..12).map(|i| i as f32).collect();
        let out = resample_to_16k(&v, 48_000);
        assert_eq!(out.len(), 4);
        assert!((out[0] - 1.0).abs() < 1e-6); // avg of 0,1,2
        assert!((out[1] - 4.0).abs() < 1e-6); // avg of 3,4,5
        assert!((out[2] - 7.0).abs() < 1e-6);
        assert!((out[3] - 10.0).abs() < 1e-6);
    }

    #[test]
    fn resample_zero_rate_is_empty() {
        assert!(resample_to_16k(&[1.0], 0).is_empty());
    }

    #[test]
    fn resample_empty_is_empty() {
        assert!(resample_to_16k(&[], 48_000).is_empty());
    }

    #[test]
    fn decodes_16k_mono_wav() {
        let wav = include_bytes!("../testdata/sample_16k_mono.wav");
        let dir = std::env::temp_dir().join("transcriber_test");
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("sample_16k_mono.wav");
        std::fs::write(&path, wav).unwrap();

        let pcm = decode_file(&path).unwrap();
        assert!(!pcm.is_empty(), "decoded PCM must not be empty");
        // 0.5 s @ 16 kHz -> ~8000 samples (small tolerance for decoder padding).
        let expected = 8000i64;
        assert!(
            (pcm.len() as i64 - expected).abs() <= 64,
            "unexpected decoded length {} (expected ~{})",
            pcm.len(),
            expected
        );
        assert!(pcm.iter().all(|s| s.is_finite() && s.abs() <= 1.0));
    }
}

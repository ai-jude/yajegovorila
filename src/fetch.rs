//! Model file loading and on-demand download (pure Rust, no native library).
//!
//! This is the ONLY module that performs network I/O (enforced by
//! scripts/check_network.py): it only ever downloads model files over GET from a
//! pinned, trusted URL. User audio and transcripts never leave the device.

use crate::error::{Error, Result};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;
use std::sync::Mutex;

#[cfg(test)]
use std::sync::atomic::{AtomicUsize, Ordering};

pub const MODELS_BASE_URL: &str =
    "https://raw.githubusercontent.com/dkaraush/tinyasr/fe093cb214523821999dc66caca0a5ba0d87c07e/models/";

/// Serializes downloads across concurrent tests so they don't race on the same
/// cache file.
static DOWNLOAD_LOCK: Mutex<()> = Mutex::new(());

/// Test-only download counter: lets tests assert that a code path performed no
/// downloads (no network) when the model is already cached.
#[cfg(test)]
static DOWNLOAD_COUNT: AtomicUsize = AtomicUsize::new(0);

/// Read a model file from `dir`, transparently gunzipping if needed (gzip magic 1f 8b).
pub fn read_model_file(dir: &Path, file: &str) -> Result<Vec<u8>> {
    let bytes = std::fs::read(dir.join(file))?;
    gunzip_if_needed(bytes)
}

/// SHA-256 of `bytes`, lowercase hex.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{:02x}", *b)).collect()
}

/// GET `url` into memory. The single network primitive of the crate.
fn download(url: &str) -> Result<Vec<u8>> {
    #[cfg(test)]
    DOWNLOAD_COUNT.fetch_add(1, Ordering::SeqCst);
    let resp = ureq::get(url)
        .call()
        .map_err(|e| Error::Model(format!("download failed: {e}")))?;
    let mut bytes = Vec::new();
    resp.into_reader().read_to_end(&mut bytes)?;
    Ok(bytes)
}

/// Download a gzipped model into `dir` if not already present, verify its
/// checksum when one is known, then return its decompressed bytes.
pub fn ensure_model(dir: &Path, file: &str) -> Result<Vec<u8>> {
    ensure_model_checked(dir, file, crate::models::checksum_for(file))
}

fn ensure_model_checked(dir: &Path, file: &str, expected: Option<&str>) -> Result<Vec<u8>> {
    let path = dir.join(file);
    if !path.exists() {
        let _guard = DOWNLOAD_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        if !path.exists() {
            std::fs::create_dir_all(dir)?;
            let url = format!("{MODELS_BASE_URL}{file}");
            let bytes = download(&url)?;
            if let Some(exp) = expected {
                let actual = sha256_hex(&bytes);
                if !actual.eq_ignore_ascii_case(exp) {
                    return Err(Error::Model(format!(
                        "checksum mismatch for {file}: expected {exp}, got {actual}"
                    )));
                }
            }
            std::fs::write(&path, &bytes)?;
        }
    }
    read_model_file(dir, file)
}

fn gunzip_if_needed(bytes: Vec<u8>) -> Result<Vec<u8>> {
    if bytes.starts_with(&[0x1f, 0x8b]) {
        let mut gz = flate2::read::GzDecoder::new(&bytes[..]);
        let mut out = Vec::new();
        gz.read_to_end(&mut out)?;
        Ok(out)
    } else {
        Ok(bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sha256_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn sha256_is_lowercase_hex_64() {
        let h = sha256_hex(b"");
        assert_eq!(h.len(), 64);
        assert!(h.chars().all(|c| c.is_ascii_hexdigit()));
    }

    #[test]
    fn models_base_url_is_pinned_https() {
        assert!(MODELS_BASE_URL.starts_with("https://raw.githubusercontent.com/dkaraush/tinyasr/"));
        assert!(
            !MODELS_BASE_URL.contains("/main/"),
            "models must be pinned to a commit, not the mutable `main` branch"
        );
    }

    #[test]
    fn ensure_model_reads_cache_without_downloading() {
        let dir = std::env::temp_dir().join("transcriber_offline_cache_test");
        std::fs::create_dir_all(&dir).unwrap();
        let file = "cached_model.bin";
        std::fs::write(dir.join(file), b"cached-bytes").unwrap();

        let before = DOWNLOAD_COUNT.load(Ordering::SeqCst);
        let bytes = ensure_model(&dir, file).unwrap();
        let after = DOWNLOAD_COUNT.load(Ordering::SeqCst);

        assert_eq!(bytes, b"cached-bytes");
        assert_eq!(
            before, after,
            "ensure_model must not download (no network) when the file is already cached"
        );
    }
}

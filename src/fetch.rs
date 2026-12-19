//! Model file loading and on-demand download (pure Rust, no native library).

use crate::error::{Error, Result};
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::Path;
use std::sync::Mutex;

pub const MODELS_BASE_URL: &str =
    "https://raw.githubusercontent.com/dkaraush/tinyasr/fe093cb214523821999dc66caca0a5ba0d87c07e/models/";

/// Serializes downloads across concurrent tests so they don't race on the same
/// cache file.
static DOWNLOAD_LOCK: Mutex<()> = Mutex::new(());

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

/// Download a gzipped model into `dir` if not already present, verify its
/// checksum when one is known, then return its decompressed bytes.
pub fn ensure_model(dir: &Path, file: &str) -> Result<Vec<u8>> {
    ensure_model_checked(dir, file, crate::models::checksum_for(file))
}

fn ensure_model_checked(dir: &Path, file: &str, expected: Option<&str>) -> Result<Vec<u8>> {
    let path = dir.join(file);
    if !path.exists() {
        let _guard = DOWNLOAD_LOCK.lock().unwrap();
        if !path.exists() {
            std::fs::create_dir_all(dir)?;
            let url = format!("{MODELS_BASE_URL}{file}");
            let resp = ureq::get(&url)
                .call()
                .map_err(|e| Error::Model(format!("download {file}: {e}")))?;
            let mut bytes = Vec::new();
            resp.into_reader().read_to_end(&mut bytes)?;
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
        // SHA-256 of "abc".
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
}

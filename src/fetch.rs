//! Model file loading and on-demand download (pure Rust, no native library).

use crate::error::{Error, Result};
use std::io::Read;
use std::path::Path;

pub const MODELS_BASE_URL: &str = "https://raw.githubusercontent.com/dkaraush/tinyasr/main/models/";

/// Read a model file from `dir`, transparently gunzipping if needed (gzip magic 1f 8b).
pub fn read_model_file(dir: &Path, file: &str) -> Result<Vec<u8>> {
    let bytes = std::fs::read(dir.join(file))?;
    gunzip_if_needed(bytes)
}

/// Download a gzipped model into `dir` if not already present, then return its
/// decompressed bytes.
pub fn ensure_model(dir: &Path, file: &str) -> Result<Vec<u8>> {
    let path = dir.join(file);
    if !path.exists() {
        std::fs::create_dir_all(dir)?;
        let url = format!("{MODELS_BASE_URL}{file}");
        let resp = ureq::get(&url)
            .call()
            .map_err(|e| Error::Model(format!("download {file}: {e}")))?;
        let mut bytes = Vec::new();
        resp.into_reader().read_to_end(&mut bytes)?;
        std::fs::write(&path, &bytes)?;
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

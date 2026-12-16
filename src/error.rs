//! Unified error type for the crate.

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),

    #[error("audio error: {0}")]
    Audio(String),

    #[error("model error: {0}")]
    Model(String),

    #[error("native error: {0}")]
    Native(String),

    #[error("unsupported: {0}")]
    Unsupported(String),

    #[error("state error: {0}")]
    State(#[from] rusqlite::Error),

    #[error("walkdir error: {0}")]
    Walkdir(#[from] walkdir::Error),
}

pub type Result<T> = std::result::Result<T, Error>;

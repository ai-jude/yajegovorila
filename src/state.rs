//! SQLite index of processed files (incremental re-scan support).

use crate::error::Result;
use rusqlite::{params, Connection, OptionalExtension};
use std::path::Path;

pub const STATUS_DONE: &str = "done";
pub const STATUS_NO_VOICE: &str = "no_voice";
pub const STATUS_NO_LANG: &str = "no_language";
pub const STATUS_ERROR: &str = "error";

pub struct Store {
    conn: Connection,
}

impl Store {
    pub fn open(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS files (
                source_path TEXT PRIMARY KEY,
                source_hash TEXT NOT NULL,
                status TEXT NOT NULL,
                language TEXT,
                output_path TEXT,
                error TEXT,
                updated_at TEXT NOT NULL
            );",
        )?;
        Ok(Self { conn })
    }

    /// True when this source path + fingerprint was already transcribed successfully.
    pub fn is_processed(&self, source: &str, hash: &str) -> Result<bool> {
        let exists: Option<i64> = self
            .conn
            .query_row(
                "SELECT 1 FROM files WHERE source_path = ?1 AND source_hash = ?2 AND status = ?3",
                params![source, hash, STATUS_DONE],
                |r| r.get(0),
            )
            .optional()?;
        Ok(exists.is_some())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn upsert(
        &self,
        source: &str,
        hash: &str,
        status: &str,
        language: Option<&str>,
        output: Option<&str>,
        error: Option<&str>,
    ) -> Result<()> {
        let now = unix_seconds().to_string();
        self.conn.execute(
            "INSERT INTO files (source_path, source_hash, status, language, output_path, error, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(source_path) DO UPDATE SET
               source_hash = excluded.source_hash,
               status = excluded.status,
               language = excluded.language,
               output_path = excluded.output_path,
               error = excluded.error,
               updated_at = excluded.updated_at",
            params![source, hash, status, language, output, error, now],
        )?;
        Ok(())
    }
}

fn unix_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

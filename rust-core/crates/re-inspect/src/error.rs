//! Error types for `re-inspect`.

use thiserror::Error;

/// Errors returned during read-only inspection, offset reads, pattern scans, diffing, or benchmarks.
#[derive(Debug, Error)]
pub enum InspectError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Unexpected end of buffer at offset {offset} (needed {needed} byte(s), {available} remaining)")]
    UnexpectedEof {
        offset: usize,
        needed: usize,
        available: usize,
    },

    #[error("Unterminated null-terminated string at offset {offset} within max {max_len} byte(s)")]
    UnterminatedString { offset: usize, max_len: usize },

    #[error("Invalid UTF-8 string at offset {offset}: {details}")]
    InvalidUtf8 { offset: usize, details: String },

    #[error("Invalid parameter: {0}")]
    InvalidParameter(String),
}

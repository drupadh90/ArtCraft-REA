//! Error types for `re-inspect`.

use thiserror::Error;

/// Errors returned during read-only inspection, schema inference, diffing, or benchmarking.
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

    #[error("Invalid parameter: {0}")]
    InvalidParameter(String),
}

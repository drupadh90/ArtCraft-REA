//! Error types for `pulseframe-rs`.

use thiserror::Error;

/// Errors emitted by clean-room format parsing, encoding, and capability checks.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CleanRoomError {
    #[error("Unexpected end of input at offset {offset} (needed {needed} byte(s), {available} remaining)")]
    UnexpectedEof {
        offset: usize,
        needed: usize,
        available: usize,
    },

    #[error("Invalid magic header: expected {expected}, found {actual}")]
    InvalidMagic {
        expected: String,
        actual: String,
    },

    #[error("Unexpected constant for field '{field}': expected {expected}, found {actual}")]
    InvalidFieldConstant {
        field: &'static str,
        expected: u64,
        actual: u64,
    },

    #[error("Chunk at offset {offset} declares length {declared} exceeding remaining {remaining} byte(s)")]
    ChunkOutOfBounds {
        offset: usize,
        declared: usize,
        remaining: usize,
    },

    #[error("Invalid chunk tag at offset {offset}")]
    InvalidChunkTag {
        offset: usize,
    },

    #[error("I/O failure: {0}")]
    Io(String),
}

impl From<std::io::Error> for CleanRoomError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err.to_string())
    }
}

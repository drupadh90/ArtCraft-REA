//! Error types for `studio-blend-rs`.

use thiserror::Error;

/// Errors emitted by clean-room format parsing, encoding, state transitions, and capability checks.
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

    #[error("Invalid signature/magic in region '{region}': expected {expected}, found {actual}")]
    InvalidRegionMagic {
        region: &'static str,
        expected: String,
        actual: String,
    },

    #[error("Unknown clean-room capability '{0}'")]
    UnknownCapability(String),

    #[error("Unexpected constant for field '{field}': expected {expected}, found {actual}")]
    InvalidFieldConstant {
        field: &'static str,
        expected: u64,
        actual: u64,
    },

    #[error("Declared total size {expected} byte(s) does not match actual input size {actual} byte(s)")]
    SizeMismatch {
        expected: usize,
        actual: usize,
    },

    #[error("Declared chunk count {expected} does not match parsed chunk count {actual}")]
    ChunkCountMismatch {
        expected: usize,
        actual: usize,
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

    #[error("Unterminated string at offset {offset}")]
    UnterminatedString {
        offset: usize,
    },

    #[error("Invalid UTF-8 string at offset {offset}")]
    InvalidUtf8 {
        offset: usize,
    },

    #[error("Invalid state transition from {from} on event {event}")]
    InvalidTransition {
        from: &'static str,
        event: &'static str,
    },

    #[error("I/O failure: {0}")]
    Io(String),
}

impl From<std::io::Error> for CleanRoomError {
    fn from(err: std::io::Error) -> Self {
        Self::Io(err.to_string())
    }
}

//! Bounds-checked binary cursor, known magic signatures, and safe ASCII extraction.

use crate::error::InspectError;
use serde::{Deserialize, Serialize};

/// Known public container/format signature match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignatureMatch {
    pub name: String,
    pub category: String,
    pub offset: usize,
    pub magic_hex: String,
}

/// ASCII string discovered inside a byte buffer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExtractedString {
    pub offset: usize,
    pub value: String,
}

/// Candidate fixed-width header scalar parsed safely at an aligned offset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CandidateHeaderWord {
    pub offset: usize,
    pub u16_le: u16,
    pub u16_be: u16,
    pub u32_le: Option<u32>,
    pub u32_be: Option<u32>,
    pub ascii_preview: String,
}

/// Bounds-checked read-only cursor over an immutable byte slice.
#[derive(Debug, Clone, Copy)]
pub struct SafeCursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> SafeCursor<'a> {
    /// Creates a new cursor positioned at byte 0.
    pub fn new(data: &'a [u8]) -> Self {
        Self { data, pos: 0 }
    }

    /// Current byte offset.
    pub fn position(&self) -> usize {
        self.pos
    }

    /// Remaining unread bytes.
    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    /// Reads an exact slice of `len` bytes or returns `UnexpectedEof`.
    pub fn read_bytes(&mut self, len: usize) -> Result<&'a [u8], InspectError> {
        let available = self.remaining();
        if available < len {
            return Err(InspectError::UnexpectedEof {
                offset: self.pos,
                needed: len,
                available,
            });
        }
        let slice = &self.data[self.pos..self.pos + len];
        self.pos += len;
        Ok(slice)
    }

    /// Reads a little-endian `u16`.
    pub fn read_u16_le(&mut self) -> Result<u16, InspectError> {
        let bytes = self.read_bytes(2)?;
        Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
    }

    /// Reads a big-endian `u16`.
    pub fn read_u16_be(&mut self) -> Result<u16, InspectError> {
        let bytes = self.read_bytes(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    /// Reads a little-endian `u32`.
    pub fn read_u32_le(&mut self) -> Result<u32, InspectError> {
        let bytes = self.read_bytes(4)?;
        Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    /// Reads a big-endian `u32`.
    pub fn read_u32_be(&mut self) -> Result<u32, InspectError> {
        let bytes = self.read_bytes(4)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }
}

struct MagicEntry {
    name: &'static str,
    category: &'static str,
    bytes: &'static [u8],
}

const KNOWN_SIGNATURES: &[MagicEntry] = &[
    MagicEntry {
        name: "PNG",
        category: "image",
        bytes: b"\x89PNG\r\n\x1a\n",
    },
    MagicEntry {
        name: "ZIP",
        category: "archive",
        bytes: b"PK\x03\x04",
    },
    MagicEntry {
        name: "RIFF",
        category: "multimedia-container",
        bytes: b"RIFF",
    },
    MagicEntry {
        name: "PDF",
        category: "document",
        bytes: b"%PDF-",
    },
    MagicEntry {
        name: "WASM",
        category: "bytecode",
        bytes: b"\x00asm",
    },
    MagicEntry {
        name: "ELF",
        category: "executable",
        bytes: b"\x7fELF",
    },
    MagicEntry {
        name: "PE/MZ",
        category: "executable",
        bytes: b"MZ",
    },
    MagicEntry {
        name: "SQLite3",
        category: "database",
        bytes: b"SQLite format 3\x00",
    },
    MagicEntry {
        name: "GZIP",
        category: "compressed",
        bytes: b"\x1f\x8b",
    },
    MagicEntry {
        name: "ZSTD",
        category: "compressed",
        bytes: b"\x28\xb5\x2f\xfd",
    },
];

/// Detects well-known public signatures at offset 0 and lightweight text formats.
pub fn detect_signatures(data: &[u8]) -> Vec<SignatureMatch> {
    let mut matches = Vec::new();
    for entry in KNOWN_SIGNATURES {
        if data.starts_with(entry.bytes) {
            matches.push(SignatureMatch {
                name: entry.name.to_string(),
                category: entry.category.to_string(),
                offset: 0,
                magic_hex: encode_hex(entry.bytes),
            });
        }
    }

    if matches.is_empty() && is_likely_json(data) {
        matches.push(SignatureMatch {
            name: "JSON".to_string(),
            category: "structured-text".to_string(),
            offset: 0,
            magic_hex: encode_hex(&data[..data.len().min(4)]),
        });
    }

    matches
}

fn is_likely_json(data: &[u8]) -> bool {
    let trimmed = match std::str::from_utf8(&data[..data.len().min(4096)]) {
        Ok(text) => text.trim_start(),
        Err(_) => return false,
    };
    trimmed.starts_with('{') || trimmed.starts_with('[')
}

/// Extracts printable ASCII strings of at least `min_len` bytes, capped at `max_items`.
pub fn extract_ascii_strings(
    data: &[u8],
    min_len: usize,
    max_items: usize,
) -> Vec<ExtractedString> {
    let min_len = min_len.max(2);
    let mut results = Vec::new();
    let mut start: Option<usize> = None;

    for (idx, &byte) in data.iter().enumerate() {
        if is_printable_ascii(byte) {
            if start.is_none() {
                start = Some(idx);
            }
        } else if let Some(begin) = start.take() {
            if idx - begin >= min_len {
                let value = String::from_utf8_lossy(&data[begin..idx]).to_string();
                results.push(ExtractedString {
                    offset: begin,
                    value,
                });
                if results.len() >= max_items {
                    return results;
                }
            }
        }
    }

    if let Some(begin) = start {
        if data.len() - begin >= min_len && results.len() < max_items {
            results.push(ExtractedString {
                offset: begin,
                value: String::from_utf8_lossy(&data[begin..]).to_string(),
            });
        }
    }

    results
}

/// Extracts candidate 2-byte and 4-byte aligned header fields from the first `max_header` bytes.
pub fn extract_candidate_header_words(data: &[u8], max_header: usize) -> Vec<CandidateHeaderWord> {
    let limit = data.len().min(max_header);
    let mut out = Vec::new();
    let mut offset = 0usize;

    while offset + 2 <= limit {
        let u16_le = u16::from_le_bytes([data[offset], data[offset + 1]]);
        let u16_be = u16::from_be_bytes([data[offset], data[offset + 1]]);
        let (u32_le, u32_be) = if offset + 4 <= limit {
            let chunk = [
                data[offset],
                data[offset + 1],
                data[offset + 2],
                data[offset + 3],
            ];
            (
                Some(u32::from_le_bytes(chunk)),
                Some(u32::from_be_bytes(chunk)),
            )
        } else {
            (None, None)
        };
        let preview_end = (offset + 4).min(limit);
        let ascii_preview = data[offset..preview_end]
            .iter()
            .map(|&b| if is_printable_ascii(b) { b as char } else { '.' })
            .collect();

        out.push(CandidateHeaderWord {
            offset,
            u16_le,
            u16_be,
            u32_le,
            u32_be,
            ascii_preview,
        });
        offset += 2;
    }

    out
}

/// Formats lowercase hex without external dependencies.
pub fn encode_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

/// Returns true for standard visible ASCII characters (0x20..=0x7e).
pub fn is_printable_ascii(byte: u8) -> bool {
    matches!(byte, 0x20..=0x7e)
}

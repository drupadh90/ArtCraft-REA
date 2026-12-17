//! Bounds-checked binary cursor, safe scalar/string offset reads, signatures, and ASCII extraction.

use crate::error::InspectError;
use serde::{Deserialize, Serialize};
use std::str::FromStr;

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

/// Supported typed offset read kinds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OffsetReadKind {
    U8,
    U16Le,
    U16Be,
    U32Le,
    U32Be,
    U64Le,
    U64Be,
    CStr,
    LpU8,
    LpU16Le,
    LpU16Be,
    LpU32Le,
    LpU32Be,
    Bytes(usize),
}

impl FromStr for OffsetReadKind {
    type Err = InspectError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let lower = s.trim().to_ascii_lowercase();
        match lower.as_str() {
            "u8" => Ok(Self::U8),
            "u16le" | "u16_le" => Ok(Self::U16Le),
            "u16be" | "u16_be" => Ok(Self::U16Be),
            "u32le" | "u32_le" => Ok(Self::U32Le),
            "u32be" | "u32_be" => Ok(Self::U32Be),
            "u64le" | "u64_le" => Ok(Self::U64Le),
            "u64be" | "u64_be" => Ok(Self::U64Be),
            "cstr" | "null_str" => Ok(Self::CStr),
            "lp_u8" => Ok(Self::LpU8),
            "lp_u16le" | "lp_u16_le" => Ok(Self::LpU16Le),
            "lp_u16be" | "lp_u16_be" => Ok(Self::LpU16Be),
            "lp_u32le" | "lp_u32_le" => Ok(Self::LpU32Le),
            "lp_u32be" | "lp_u32_be" => Ok(Self::LpU32Be),
            _ => {
                if let Some(rest) = lower.strip_prefix("bytes:") {
                    let count: usize = rest.parse().map_err(|_| {
                        InspectError::InvalidParameter(format!("invalid bytes:<N> width '{s}'"))
                    })?;
                    if count == 0 {
                        return Err(InspectError::InvalidParameter(
                            "bytes:<N> requires N >= 1".to_string(),
                        ));
                    }
                    Ok(Self::Bytes(count))
                } else {
                    Err(InspectError::InvalidParameter(format!(
                        "unsupported offset read type '{s}'"
                    )))
                }
            }
        }
    }
}

/// Decoded typed value returned from `read_value_at`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", content = "value", rename_all = "snake_case")]
pub enum TypedReadValue {
    Integer(u64),
    Text(String),
    HexBytes(String),
}

/// Structured result of a bounds-checked read at a byte offset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OffsetReadResult {
    pub offset: usize,
    pub bytes_consumed: usize,
    pub next_offset: usize,
    pub raw_hex: String,
    pub decoded: TypedReadValue,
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

    /// Creates a new cursor positioned at `offset` or returns `UnexpectedEof`.
    pub fn at(data: &'a [u8], offset: usize) -> Result<Self, InspectError> {
        if offset > data.len() {
            return Err(InspectError::UnexpectedEof {
                offset: data.len(),
                needed: offset.saturating_sub(data.len()),
                available: 0,
            });
        }
        Ok(Self { data, pos: offset })
    }

    /// Current byte offset.
    pub fn position(&self) -> usize {
        self.pos
    }

    /// Remaining unread bytes.
    pub fn remaining(&self) -> usize {
        self.data.len().saturating_sub(self.pos)
    }

    /// Moves cursor to `offset` within bounds.
    pub fn seek(&mut self, offset: usize) -> Result<(), InspectError> {
        if offset > self.data.len() {
            return Err(InspectError::UnexpectedEof {
                offset: self.data.len(),
                needed: offset - self.data.len(),
                available: 0,
            });
        }
        self.pos = offset;
        Ok(())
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

    /// Reads a single `u8`.
    pub fn read_u8(&mut self) -> Result<u8, InspectError> {
        Ok(self.read_bytes(1)?[0])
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

    /// Reads a little-endian `u64`.
    pub fn read_u64_le(&mut self) -> Result<u64, InspectError> {
        let bytes = self.read_bytes(8)?;
        let mut arr = [0u8; 8];
        arr.copy_from_slice(bytes);
        Ok(u64::from_le_bytes(arr))
    }

    /// Reads a big-endian `u64`.
    pub fn read_u64_be(&mut self) -> Result<u64, InspectError> {
        let bytes = self.read_bytes(8)?;
        let mut arr = [0u8; 8];
        arr.copy_from_slice(bytes);
        Ok(u64::from_be_bytes(arr))
    }

    /// Reads a null-terminated UTF-8 string up to `max_len` payload bytes.
    pub fn read_cstr(&mut self, max_len: usize) -> Result<String, InspectError> {
        let start = self.pos;
        let search_end = self.data.len().min(start.saturating_add(max_len));
        let window = &self.data[start..search_end];
        let Some(rel_nul) = window.iter().position(|&b| b == 0) else {
            return Err(InspectError::UnterminatedString {
                offset: start,
                max_len,
            });
        };
        let text_bytes = &window[..rel_nul];
        let text = std::str::from_utf8(text_bytes).map_err(|err| InspectError::InvalidUtf8 {
            offset: start,
            details: err.to_string(),
        })?;
        self.pos = start + rel_nul + 1;
        Ok(text.to_string())
    }

    /// Reads a `u8`-length-prefixed UTF-8 string.
    pub fn read_len_string_u8(&mut self) -> Result<String, InspectError> {
        let len = self.read_u8()? as usize;
        self.read_utf8_exact(len)
    }

    /// Reads a `u16` little-endian length-prefixed UTF-8 string.
    pub fn read_len_string_u16_le(&mut self) -> Result<String, InspectError> {
        let len = self.read_u16_le()? as usize;
        self.read_utf8_exact(len)
    }

    /// Reads a `u16` big-endian length-prefixed UTF-8 string.
    pub fn read_len_string_u16_be(&mut self) -> Result<String, InspectError> {
        let len = self.read_u16_be()? as usize;
        self.read_utf8_exact(len)
    }

    /// Reads a `u32` little-endian length-prefixed UTF-8 string.
    pub fn read_len_string_u32_le(&mut self) -> Result<String, InspectError> {
        let len = self.read_u32_le()? as usize;
        self.read_utf8_exact(len)
    }

    /// Reads a `u32` big-endian length-prefixed UTF-8 string.
    pub fn read_len_string_u32_be(&mut self) -> Result<String, InspectError> {
        let len = self.read_u32_be()? as usize;
        self.read_utf8_exact(len)
    }

    fn read_utf8_exact(&mut self, len: usize) -> Result<String, InspectError> {
        let start = self.pos;
        let bytes = self.read_bytes(len)?;
        let text = std::str::from_utf8(bytes).map_err(|err| InspectError::InvalidUtf8 {
            offset: start,
            details: err.to_string(),
        })?;
        Ok(text.to_string())
    }
}

/// Safely reads and decodes a scalar, string, or fixed slice at `offset`.
pub fn read_value_at(
    data: &[u8],
    offset: usize,
    kind: OffsetReadKind,
    max_str_len: usize,
) -> Result<OffsetReadResult, InspectError> {
    let mut cursor = SafeCursor::at(data, offset)?;
    let decoded = match kind {
        OffsetReadKind::U8 => TypedReadValue::Integer(u64::from(cursor.read_u8()?)),
        OffsetReadKind::U16Le => TypedReadValue::Integer(u64::from(cursor.read_u16_le()?)),
        OffsetReadKind::U16Be => TypedReadValue::Integer(u64::from(cursor.read_u16_be()?)),
        OffsetReadKind::U32Le => TypedReadValue::Integer(u64::from(cursor.read_u32_le()?)),
        OffsetReadKind::U32Be => TypedReadValue::Integer(u64::from(cursor.read_u32_be()?)),
        OffsetReadKind::U64Le => TypedReadValue::Integer(cursor.read_u64_le()?),
        OffsetReadKind::U64Be => TypedReadValue::Integer(cursor.read_u64_be()?),
        OffsetReadKind::CStr => TypedReadValue::Text(cursor.read_cstr(max_str_len)?),
        OffsetReadKind::LpU8 => TypedReadValue::Text(cursor.read_len_string_u8()?),
        OffsetReadKind::LpU16Le => TypedReadValue::Text(cursor.read_len_string_u16_le()?),
        OffsetReadKind::LpU16Be => TypedReadValue::Text(cursor.read_len_string_u16_be()?),
        OffsetReadKind::LpU32Le => TypedReadValue::Text(cursor.read_len_string_u32_le()?),
        OffsetReadKind::LpU32Be => TypedReadValue::Text(cursor.read_len_string_u32_be()?),
        OffsetReadKind::Bytes(len) => TypedReadValue::HexBytes(encode_hex(cursor.read_bytes(len)?)),
    };
    let next_offset = cursor.position();
    let raw_hex = encode_hex(&data[offset..next_offset]);

    Ok(OffsetReadResult {
        offset,
        bytes_consumed: next_offset - offset,
        next_offset,
        raw_hex,
        decoded,
    })
}

struct MagicEntry {
    name: &'static str,
    category: &'static str,
    offset: usize,
    bytes: &'static [u8],
}

const KNOWN_SIGNATURES: &[MagicEntry] = &[
    MagicEntry {
        name: "PNG",
        category: "image",
        offset: 0,
        bytes: b"\x89PNG\r\n\x1a\n",
    },
    MagicEntry {
        name: "JPEG",
        category: "image",
        offset: 0,
        bytes: b"\xff\xd8\xff",
    },
    MagicEntry {
        name: "GIF87a",
        category: "image",
        offset: 0,
        bytes: b"GIF87a",
    },
    MagicEntry {
        name: "GIF89a",
        category: "image",
        offset: 0,
        bytes: b"GIF89a",
    },
    MagicEntry {
        name: "BMP",
        category: "image",
        offset: 0,
        bytes: b"BM",
    },
    MagicEntry {
        name: "ZIP",
        category: "archive",
        offset: 0,
        bytes: b"PK\x03\x04",
    },
    MagicEntry {
        name: "RIFF",
        category: "multimedia-container",
        offset: 0,
        bytes: b"RIFF",
    },
    MagicEntry {
        name: "OGG",
        category: "multimedia-container",
        offset: 0,
        bytes: b"OggS",
    },
    MagicEntry {
        name: "FLAC",
        category: "audio",
        offset: 0,
        bytes: b"fLaC",
    },
    MagicEntry {
        name: "PDF",
        category: "document",
        offset: 0,
        bytes: b"%PDF-",
    },
    MagicEntry {
        name: "WASM",
        category: "bytecode",
        offset: 0,
        bytes: b"\x00asm",
    },
    MagicEntry {
        name: "ELF",
        category: "executable",
        offset: 0,
        bytes: b"\x7fELF",
    },
    MagicEntry {
        name: "PE/MZ",
        category: "executable",
        offset: 0,
        bytes: b"MZ",
    },
    MagicEntry {
        name: "SQLite3",
        category: "database",
        offset: 0,
        bytes: b"SQLite format 3\x00",
    },
    MagicEntry {
        name: "GZIP",
        category: "compressed",
        offset: 0,
        bytes: b"\x1f\x8b",
    },
    MagicEntry {
        name: "ZSTD",
        category: "compressed",
        offset: 0,
        bytes: b"\x28\xb5\x2f\xfd",
    },
    MagicEntry {
        name: "TAR (ustar)",
        category: "archive",
        offset: 257,
        bytes: b"ustar",
    },
    MagicEntry {
        name: "MBR/x86 Boot Sector",
        category: "disk-boot-sector",
        offset: 510,
        bytes: b"\x55\xaa",
    },
    MagicEntry {
        name: "ISO-9660",
        category: "disk-image",
        offset: 32769,
        bytes: b"CD001",
    },
];

/// Detects well-known public signatures at fixed offsets and lightweight text formats.
pub fn detect_signatures(data: &[u8]) -> Vec<SignatureMatch> {
    let mut matches = Vec::new();
    for entry in KNOWN_SIGNATURES {
        let Some(end) = entry.offset.checked_add(entry.bytes.len()) else {
            continue;
        };
        if data.len() >= end && &data[entry.offset..end] == entry.bytes {
            matches.push(SignatureMatch {
                name: entry.name.to_string(),
                category: entry.category.to_string(),
                offset: entry.offset,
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

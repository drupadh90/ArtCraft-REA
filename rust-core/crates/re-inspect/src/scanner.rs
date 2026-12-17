//! Parallel wildcard-hex / ASCII pattern scanning and FourCC+length chunk walking.

use crate::error::InspectError;
use crate::header::{encode_hex, is_printable_ascii};
use crate::schema::DetectedEndianness;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Single byte pattern token supporting exact matches or `??` wildcards.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternToken {
    Exact(u8),
    Wildcard,
}

/// Pattern match hit inside an inspected buffer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatternHit {
    pub offset: usize,
    pub length: usize,
    pub matched_hex: String,
    pub matched_ascii: String,
}

/// Complete pattern scan report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PatternScanReport {
    pub pattern: String,
    pub pattern_bytes: usize,
    pub hit_count: usize,
    pub truncated: bool,
    pub hits: Vec<PatternHit>,
}

/// Individual TLV chunk discovered by `scan_chunks`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScannedChunk {
    pub index: usize,
    pub header_offset: usize,
    pub tag: String,
    pub payload_offset: usize,
    pub payload_len: usize,
    pub payload_sha256: String,
    pub ascii_preview: String,
}

/// Structural chunk walk report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChunkScanReport {
    pub start_offset: usize,
    pub endianness: DetectedEndianness,
    pub chunk_count: usize,
    pub bytes_consumed: usize,
    pub clean_eof: bool,
    pub stop_reason: String,
    pub chunks: Vec<ScannedChunk>,
}

/// Parses a hex pattern string such as `"50 46 ?? 4D"` into tokens.
pub fn parse_hex_pattern(pattern: &str) -> Result<Vec<PatternToken>, InspectError> {
    let tokens_raw: Vec<&str> = pattern.split_whitespace().collect();
    let parts: Vec<String> = if tokens_raw.len() > 1 {
        tokens_raw.into_iter().map(str::to_string).collect()
    } else {
        let compact: String = pattern.chars().filter(|c| !c.is_whitespace()).collect();
        if compact.is_empty() || compact.len() % 2 != 0 {
            return Err(InspectError::InvalidParameter(
                "hex pattern must contain space-separated bytes or even-length hex/?? pairs (or use --ascii <text> / --pattern ascii:<text>)"
                    .to_string(),
            ));
        }
        compact
            .as_bytes()
            .chunks_exact(2)
            .map(|c| String::from_utf8_lossy(c).to_string())
            .collect()
    };

    if parts.is_empty() {
        return Err(InspectError::InvalidParameter(
            "pattern must not be empty".to_string(),
        ));
    }

    let mut tokens = Vec::with_capacity(parts.len());
    for part in parts {
        if part == "??" || part == "**" {
            tokens.push(PatternToken::Wildcard);
        } else if part.len() == 2 {
            let val = u8::from_str_radix(&part, 16).map_err(|_| {
                InspectError::InvalidParameter(format!(
                    "invalid hex pattern byte '{part}' (for ASCII search use --ascii <text> or --pattern ascii:<text>)"
                ))
            })?;
            tokens.push(PatternToken::Exact(val));
        } else {
            return Err(InspectError::InvalidParameter(format!(
                "invalid pattern token '{part}' (expected 2 hex digits or '??'; for ASCII use --ascii <text> or --pattern ascii:<text>)"
            )));
        }
    }

    Ok(tokens)
}

/// Scans `data` using `--pattern` syntax: hex by default, or `ascii:<text>` / `hex:<hex>`.
pub fn scan_pattern(
    data: &[u8],
    pattern: &str,
    max_hits: usize,
) -> Result<PatternScanReport, InspectError> {
    if let Some(text) = pattern.strip_prefix("ascii:") {
        return scan_ascii_pattern(data, text, max_hits);
    }
    let hex_spec = pattern.strip_prefix("hex:").unwrap_or(pattern);
    scan_hex_pattern(data, hex_spec, max_hits)
}

/// Scans `data` for an ASCII substring in parallel via `rayon`.
pub fn scan_ascii_pattern(
    data: &[u8],
    needle: &str,
    max_hits: usize,
) -> Result<PatternScanReport, InspectError> {
    if needle.is_empty() {
        return Err(InspectError::InvalidParameter(
            "ASCII pattern must not be empty".to_string(),
        ));
    }
    let tokens: Vec<PatternToken> = needle.bytes().map(PatternToken::Exact).collect();
    Ok(scan_tokens_parallel(data, &tokens, needle, max_hits))
}

/// Scans `data` for a hex pattern (with optional `??` wildcards) in parallel via `rayon`.
pub fn scan_hex_pattern(
    data: &[u8],
    hex_pattern: &str,
    max_hits: usize,
) -> Result<PatternScanReport, InspectError> {
    let tokens = parse_hex_pattern(hex_pattern)?;
    Ok(scan_tokens_parallel(data, &tokens, hex_pattern, max_hits))
}

fn scan_tokens_parallel(
    data: &[u8],
    tokens: &[PatternToken],
    label: &str,
    max_hits: usize,
) -> PatternScanReport {
    let pat_len = tokens.len();
    if pat_len == 0 || data.len() < pat_len || max_hits == 0 {
        return PatternScanReport {
            pattern: label.to_string(),
            pattern_bytes: pat_len,
            hit_count: 0,
            truncated: false,
            hits: Vec::new(),
        };
    }

    let last_start = data.len() - pat_len;
    let slice_positions: Vec<usize> = (0..=last_start).collect();
    let matched_offsets: Vec<usize> = slice_positions
        .par_chunks(4096)
        .flat_map_iter(|chunk| {
            chunk
                .iter()
                .copied()
                .filter(|&offset| matches_at(&data[offset..offset + pat_len], tokens))
        })
        .collect();

    let truncated = matched_offsets.len() > max_hits;
    let hits: Vec<PatternHit> = matched_offsets
        .into_iter()
        .take(max_hits)
        .map(|offset| {
            let slice = &data[offset..offset + pat_len];
            let matched_ascii = slice
                .iter()
                .map(|&b| if is_printable_ascii(b) { b as char } else { '.' })
                .collect();
            PatternHit {
                offset,
                length: pat_len,
                matched_hex: encode_hex(slice),
                matched_ascii,
            }
        })
        .collect();

    PatternScanReport {
        pattern: label.to_string(),
        pattern_bytes: pat_len,
        hit_count: hits.len(),
        truncated,
        hits,
    }
}

fn matches_at(window: &[u8], tokens: &[PatternToken]) -> bool {
    window.iter().zip(tokens.iter()).all(|(&byte, &tok)| match tok {
        PatternToken::Exact(expected) => byte == expected,
        PatternToken::Wildcard => true,
    })
}

/// Safely walks sequential FourCC + `u32` length TLV chunks starting at `start_offset`.
pub fn scan_chunks(
    data: &[u8],
    start_offset: usize,
    endianness: DetectedEndianness,
) -> Result<ChunkScanReport, InspectError> {
    if start_offset > data.len() {
        return Err(InspectError::UnexpectedEof {
            offset: data.len(),
            needed: start_offset - data.len(),
            available: 0,
        });
    }

    let mut pos = start_offset;
    let mut chunks = Vec::new();
    let mut stop_reason = "reached_eof".to_string();

    while pos < data.len() {
        if pos + 8 > data.len() {
            stop_reason = format!("truncated_chunk_header_at_{pos}");
            break;
        }
        let tag_bytes = &data[pos..pos + 4];
        if !tag_bytes
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b' ')
        {
            stop_reason = format!("non_ascii_tag_at_{pos}");
            break;
        }
        let tag = String::from_utf8_lossy(tag_bytes).to_string();
        let len_arr = [data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]];
        let payload_len = match endianness {
            DetectedEndianness::Little => u32::from_le_bytes(len_arr) as usize,
            DetectedEndianness::Big => u32::from_be_bytes(len_arr) as usize,
        };
        let payload_offset = pos + 8;
        let Some(next) = payload_offset.checked_add(payload_len) else {
            stop_reason = format!("length_overflow_at_{pos}");
            break;
        };
        if next > data.len() {
            stop_reason = format!(
                "chunk_out_of_bounds_at_{pos}_declared_{payload_len}_remaining_{}",
                data.len() - payload_offset
            );
            break;
        }

        let payload = &data[payload_offset..next];
        let digest = Sha256::digest(payload);
        let preview_len = payload.len().min(32);
        let ascii_preview = payload[..preview_len]
            .iter()
            .map(|&b| if is_printable_ascii(b) { b as char } else { '.' })
            .collect();

        chunks.push(ScannedChunk {
            index: chunks.len(),
            header_offset: pos,
            tag,
            payload_offset,
            payload_len,
            payload_sha256: format!("{digest:x}"),
            ascii_preview,
        });
        pos = next;
    }

    Ok(ChunkScanReport {
        start_offset,
        endianness,
        chunk_count: chunks.len(),
        bytes_consumed: pos - start_offset,
        clean_eof: pos == data.len(),
        stop_reason,
        chunks,
    })
}

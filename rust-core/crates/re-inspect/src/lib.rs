//! Safe, read-only byte/header inspection, schema inference, diffing, and benchmarks.

pub mod bench;
pub mod diff;
pub mod entropy;
pub mod error;
pub mod header;
pub mod schema;

use entropy::{analyze_entropy_parallel, EntropySummary};
use error::InspectError;
use header::{
    detect_signatures, encode_hex, extract_ascii_strings, extract_candidate_header_words,
    CandidateHeaderWord, ExtractedString, SignatureMatch,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::fs;
use std::path::Path;

/// Configuration options controlling safe artifact inspection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InspectOptions {
    pub chunk_size: usize,
    pub min_string_len: usize,
    pub max_strings: usize,
    pub hex_head_bytes: usize,
    pub max_header_words: usize,
}

impl Default for InspectOptions {
    fn default() -> Self {
        Self {
            chunk_size: 4096,
            min_string_len: 4,
            max_strings: 64,
            hex_head_bytes: 64,
            max_header_words: 32,
        }
    }
}

/// Complete read-only inspection packet produced for clean-room evidence gathering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InspectionPacket {
    pub sha256: String,
    pub size_bytes: usize,
    pub hexdump_head: String,
    pub detected_signatures: Vec<SignatureMatch>,
    pub entropy: EntropySummary,
    pub candidate_header_words: Vec<CandidateHeaderWord>,
    pub ascii_strings: Vec<ExtractedString>,
}

/// Safely inspects a file on disk without executing or modifying it.
pub fn inspect_file(
    path: impl AsRef<Path>,
    options: InspectOptions,
) -> Result<InspectionPacket, InspectError> {
    let data = fs::read(path)?;
    Ok(inspect_bytes(&data, options))
}

/// Safely inspects an in-memory byte slice.
pub fn inspect_bytes(data: &[u8], options: InspectOptions) -> InspectionPacket {
    let digest = Sha256::digest(data);
    let sha256 = format!("{digest:x}");
    let head_len = data.len().min(options.hex_head_bytes);
    let hexdump_head = encode_hex(&data[..head_len]);
    let detected_signatures = detect_signatures(data);
    let entropy = analyze_entropy_parallel(data, options.chunk_size);
    let candidate_header_words = extract_candidate_header_words(data, options.max_header_words);
    let ascii_strings = extract_ascii_strings(data, options.min_string_len, options.max_strings);

    InspectionPacket {
        sha256,
        size_bytes: data.len(),
        hexdump_head,
        detected_signatures,
        entropy,
        candidate_header_words,
        ascii_strings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::benchmark_bytes;
    use crate::diff::diff_bytes;
    use crate::entropy::ContentClassification;
    use crate::header::SafeCursor;
    use crate::schema::{infer_schema_from_slices, DetectedEndianness};

    fn make_sample_container(tag: &[u8; 4], payload: &[u8]) -> Vec<u8> {
        let mut buf = Vec::new();
        buf.extend_from_slice(b"PFRM");
        buf.extend_from_slice(&1u16.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes());
        let total_len = (16 + 8 + payload.len()) as u32;
        buf.extend_from_slice(&total_len.to_le_bytes());
        buf.extend_from_slice(&1u32.to_le_bytes());
        buf.extend_from_slice(tag);
        buf.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        buf.extend_from_slice(payload);
        buf
    }

    #[test]
    fn cursor_rejects_truncated_reads_safely() {
        let mut cursor = SafeCursor::new(&[0x01, 0x02]);
        assert_eq!(cursor.read_u16_le().unwrap(), 0x0201);
        let err = cursor.read_u32_le().unwrap_err();
        assert!(matches!(err, InspectError::UnexpectedEof { .. }));
    }

    #[test]
    fn inspects_signatures_entropy_and_strings() {
        let mut png_like = Vec::from(b"\x89PNG\r\n\x1a\nIHDR".as_slice());
        png_like.extend_from_slice(&[0u8; 32]);
        let packet = inspect_bytes(&png_like, InspectOptions::default());

        assert_eq!(packet.size_bytes, png_like.len());
        assert_eq!(packet.detected_signatures[0].name, "PNG");
        assert!(packet
            .ascii_strings
            .iter()
            .any(|item| item.value.contains("IHDR")));
        assert_ne!(packet.entropy.classification, ContentClassification::Empty);
    }

    #[test]
    fn infers_length_and_tlv_layout_across_samples() {
        let sample_a = make_sample_container(b"META", b"alpha");
        let sample_b = make_sample_container(b"DATA", b"hello-clean-room");

        let report = infer_schema_from_slices(&[&sample_a, &sample_b]).unwrap();
        assert_eq!(report.common_prefix_len, 8);
        assert!(report.common_prefix_ascii.starts_with("PFRM"));
        assert!(report
            .length_hypotheses
            .iter()
            .any(|h| h.offset == 8
                && h.endianness == DetectedEndianness::Little
                && h.relationship == "equals_total_size"));
        assert!(report
            .tlv_hypotheses
            .iter()
            .any(|t| t.start_offset == 16 && t.length_endianness == DetectedEndianness::Little));
    }

    #[test]
    fn diffs_bytes_and_benchmarks_cleanly() {
        let a = make_sample_container(b"DATA", b"payload-one");
        let b = make_sample_container(b"DATA", b"payload-two");
        let diff = diff_bytes(&a, &b, 16);
        assert_eq!(diff.size_delta, 0);
        assert_eq!(diff.regions.len(), 1);
        assert!(diff.similarity_ratio > 0.85);

        let bench = benchmark_bytes(&a, 4);
        assert_eq!(bench.checksum_acc, 0);
        assert_eq!(bench.total_bytes_scanned, a.len() * 4);
    }
}

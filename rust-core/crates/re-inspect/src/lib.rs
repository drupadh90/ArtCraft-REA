//! Safe, read-only byte/header inspection, offset reads, pattern/chunk scanning, schema inference, diffing, and benchmarks.

pub mod audit;
pub mod bench;
pub mod diff;
pub mod entropy;
pub mod error;
pub mod header;
pub mod scanner;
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
    use crate::header::{read_value_at, OffsetReadKind, SafeCursor, TypedReadValue};
    use crate::scanner::{scan_ascii_pattern, scan_chunks, scan_hex_pattern};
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
    fn safe_cursor_reads_all_scalar_and_string_encodings() {
        let mut buf = Vec::new();
        buf.push(0x2a);
        buf.extend_from_slice(&0x1234u16.to_be_bytes());
        buf.extend_from_slice(&0xdead_beef_cafe_babeu64.to_le_bytes());
        buf.extend_from_slice(b"hello\x00");
        buf.push(5);
        buf.extend_from_slice(b"world");
        buf.extend_from_slice(&4u16.to_le_bytes());
        buf.extend_from_slice(b"rust");

        let r0 = read_value_at(&buf, 0, OffsetReadKind::U8, 256).unwrap();
        assert_eq!(r0.decoded, TypedReadValue::Integer(0x2a));
        let r1 = read_value_at(&buf, r0.next_offset, OffsetReadKind::U16Be, 256).unwrap();
        assert_eq!(r1.decoded, TypedReadValue::Integer(0x1234));
        let r2 = read_value_at(&buf, r1.next_offset, OffsetReadKind::U64Le, 256).unwrap();
        assert_eq!(r2.decoded, TypedReadValue::Integer(0xdead_beef_cafe_babe));
        let r3 = read_value_at(&buf, r2.next_offset, OffsetReadKind::CStr, 256).unwrap();
        assert_eq!(r3.decoded, TypedReadValue::Text("hello".to_string()));
        let r4 = read_value_at(&buf, r3.next_offset, OffsetReadKind::LpU8, 256).unwrap();
        assert_eq!(r4.decoded, TypedReadValue::Text("world".to_string()));
        let r5 = read_value_at(&buf, r4.next_offset, OffsetReadKind::LpU16Le, 256).unwrap();
        assert_eq!(r5.decoded, TypedReadValue::Text("rust".to_string()));
    }

    #[test]
    fn scans_wildcard_patterns_and_tlv_chunks() {
        let sample = make_sample_container(b"META", b"clean-room");
        let hex_hits = scan_hex_pattern(&sample, "50 46 ?? 4D", 16).unwrap();
        assert_eq!(hex_hits.hit_count, 1);
        assert_eq!(hex_hits.hits[0].offset, 0);

        let ascii_hits = scan_ascii_pattern(&sample, "META", 16).unwrap();
        assert_eq!(ascii_hits.hit_count, 1);
        assert_eq!(ascii_hits.hits[0].offset, 16);

        let chunk_scan = scan_chunks(&sample, 16, DetectedEndianness::Little).unwrap();
        assert!(chunk_scan.clean_eof);
        assert_eq!(chunk_scan.chunk_count, 1);
        assert_eq!(chunk_scan.chunks[0].tag, "META");
        assert_eq!(chunk_scan.chunks[0].payload_len, 10);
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
    fn diffs_bytes_with_scalar_deltas_and_tail_extensions() {
        let a = make_sample_container(b"DATA", b"payload-one");
        let mut b = make_sample_container(b"DATA", b"payload-two");
        b[6..8].copy_from_slice(&2u16.to_le_bytes());

        let diff = diff_bytes(&a, &b, 16);
        assert_eq!(diff.size_delta, 0);
        assert_eq!(diff.regions.len(), 2);
        assert_eq!(diff.regions[0].offset, 6);
        assert!(diff.regions[0]
            .scalar_candidates
            .iter()
            .any(|s| s.width_bytes == 2 && s.endianness == "little" && s.left_value == 0 && s.right_value == 2));

        let extended = make_sample_container(b"DATA", b"payload-one-extended");
        let tail_diff = diff_bytes(&a, &extended, 16);
        assert!(tail_diff.size_delta > 0);
        assert!(tail_diff.regions.iter().any(|r| r.offset == a.len()));

        let bench = benchmark_bytes(&a, 4);
        assert_eq!(bench.checksum_acc, 0);
        assert_eq!(bench.total_bytes_scanned, a.len() * 4);
    }

    #[test]
    fn audits_rust_crate_for_todo_and_unimplemented_stubs() {
        use crate::audit::audit_rust_crate;
        use std::time::{SystemTime, UNIX_EPOCH};

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("artcraft-audit-{nanos}"));
        let src = root.join("src");
        fs::create_dir_all(&src).unwrap();
        fs::write(
            src.join("clean.rs"),
            "pub fn ok() -> &'static str { \"no todo!() inside strings\" }\n",
        )
        .unwrap();
        let clean_report = audit_rust_crate(&root).unwrap();
        assert!(clean_report.clean);

        fs::write(
            src.join("stub.rs"),
            "pub fn incomplete() -> u32 {\n    todo!(\"finish me\")\n}\n",
        )
        .unwrap();
        let dirty_report = audit_rust_crate(&root).unwrap();
        assert!(!dirty_report.clean);
        assert_eq!(dirty_report.findings[0].kind, "todo_macro");

        let _ = fs::remove_dir_all(&root);
    }
}

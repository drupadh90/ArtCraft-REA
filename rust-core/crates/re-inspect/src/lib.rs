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
            min_string_len: 3,
            max_strings: 128,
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

    #[test]
    fn infer_ground_truth_identical_differ_at_zero_diff_lengths_and_empty() {
        // 1. Empty slice list -> error
        assert!(matches!(
            infer_schema_from_slices(&[]),
            Err(InspectError::InvalidParameter(_))
        ));

        // 2. Empty buffers -> zero prefix, zero invariants
        let empty_report = infer_schema_from_slices(&[&[], &[]]).unwrap();
        assert_eq!(empty_report.min_size, 0);
        assert_eq!(empty_report.max_size, 0);
        assert_eq!(empty_report.common_prefix_len, 0);
        assert!(empty_report.invariant_offsets.is_empty());

        // 3. Identical buffers larger than 64 bytes -> full exact count
        let identical = vec![0x4au8; 192];
        let id_report = infer_schema_from_slices(&[&identical, &identical]).unwrap();
        assert_eq!(id_report.common_prefix_len, 192);
        assert_eq!(id_report.invariant_offsets.len(), 192);
        assert_eq!(id_report.invariant_offsets[191], 191);

        // 4. Differ at offset 0 -> common_prefix_len == 0, non-zero offsets still invariant
        let mut diff0_a = vec![0xabu8; 100];
        let mut diff0_b = vec![0xabu8; 100];
        diff0_a[0] = 0x11;
        diff0_b[0] = 0x22;
        let diff0_report = infer_schema_from_slices(&[&diff0_a, &diff0_b]).unwrap();
        assert_eq!(diff0_report.common_prefix_len, 0);
        assert_eq!(diff0_report.invariant_offsets.len(), 99);
        assert_eq!(diff0_report.invariant_offsets[0], 1);

        // 5. Different lengths with 84-byte prefix and 4519 invariant offsets (regression for 64B cap)
        let img_a = vec![0x5au8; 5000];
        let mut img_b = vec![0x5au8; 6000];
        for i in 84..(84 + 481) {
            img_b[i] ^= 0xff;
        }
        // Remaining 5000 - 481 = 4519 invariant offsets in [0..5000), prefix = 84
        let multi_report = infer_schema_from_slices(&[&img_a, &img_b]).unwrap();
        assert_eq!(multi_report.min_size, 5000);
        assert_eq!(multi_report.max_size, 6000);
        assert_eq!(multi_report.common_prefix_len, 84);
        assert_eq!(multi_report.invariant_offsets.len(), 4519);
    }

    #[test]
    fn detects_boot_sector_tar_short_strings_and_scan_pattern_modes() {
        let mut sector = vec![0u8; 512];
        sector[510] = 0x55;
        sector[511] = 0xaa;
        sector[257..262].copy_from_slice(b"ustar");
        sector[10..13].copy_from_slice(b"cat");
        sector[20..23].copy_from_slice(b"ver");
        sector[30..32].copy_from_slice(b"ls");

        let pkt_default = inspect_bytes(&sector, InspectOptions::default());
        assert!(pkt_default
            .detected_signatures
            .iter()
            .any(|s| s.name == "MBR/x86 Boot Sector" && s.offset == 510));
        assert!(pkt_default
            .detected_signatures
            .iter()
            .any(|s| s.name == "TAR (ustar)" && s.offset == 257));
        assert!(pkt_default.ascii_strings.iter().any(|s| s.value == "cat"));
        assert!(pkt_default.ascii_strings.iter().any(|s| s.value == "ver"));

        let mut opts2 = InspectOptions::default();
        opts2.min_string_len = 2;
        let pkt_min2 = inspect_bytes(&sector, opts2);
        assert!(pkt_min2.ascii_strings.iter().any(|s| s.value == "ls"));

        let hits = crate::scanner::scan_pattern(&sector, "ascii:ustar", 8).unwrap();
        assert_eq!(hits.hit_count, 1);
        assert_eq!(hits.hits[0].offset, 257);

        let err = crate::scanner::scan_pattern(&sector, "invalid_ascii", 8).unwrap_err();
        assert!(err.to_string().contains("--ascii"));
    }

    #[test]
    fn diff_json_always_includes_scalar_candidates_key() {
        let left = vec![b'A'; 20];
        let mut right = vec![b'B'; 24];
        right[..8].copy_from_slice(&left[..8]);
        let report = diff_bytes(&left, &right, 16);
        let serialized = serde_json::to_string(&report).unwrap();
        assert!(serialized.contains("\"scalar_candidates\""));
    }

    #[test]
    fn audit_flags_descriptor_only_stubs_and_similarity_violations() {
        use crate::audit::{audit_rust_crate, similarity_audit_crate, SimilarityAuditConfig};
        use sha2::{Digest, Sha256};
        use std::time::{SystemTime, UNIX_EPOCH};

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("artcraft-sim-audit-{nanos}"));
        let src = root.join("src");
        let assets = root.join("assets");
        fs::create_dir_all(&src).unwrap();
        fs::create_dir_all(&assets).unwrap();

        fs::write(
            src.join("capabilities.rs"),
            "pub struct CapabilityDescriptor;\npub fn parse_descriptor() -> CapabilityDescriptor { CapabilityDescriptor }\n",
        )
        .unwrap();
        let stub_report = audit_rust_crate(&root).unwrap();
        assert!(!stub_report.clean);
        assert!(stub_report
            .findings
            .iter()
            .any(|f| f.kind == "descriptor_only_stub"));

        fs::write(
            src.join("capabilities.rs"),
            "pub fn parse_descriptor() -> &'static str { \"ok\" }\npub fn execute_capability(name: &str) -> bool { name == \"VendorOS\" }\n",
        )
        .unwrap();
        let copied_icon = b"fake-proprietary-icon-bytes";
        fs::write(assets.join("logo.png"), copied_icon).unwrap();
        let forbidden_hash = format!("{:x}", Sha256::digest(copied_icon));
        fs::write(
            root.join("README.md"),
            "# CleanOS\n\nUnofficial clean-room reimplementation, not affiliated with VendorOS.\n",
        )
        .unwrap();

        let sim_fail = similarity_audit_crate(
            &root,
            &SimilarityAuditConfig {
                target_brands: vec!["VendorOS".to_string()],
                forbidden_strings: vec!["PFRM".to_string()],
                forbidden_asset_sha256: vec![forbidden_hash],
                allowed_interop_strings: vec!["PFRM".to_string()],
            },
        )
        .unwrap();
        assert!(!sim_fail.clean);
        assert!(sim_fail.findings.iter().any(|f| f.kind == "target_brand_leak"));
        assert!(sim_fail.findings.iter().any(|f| f.kind == "copied_asset_hash"));

        // Verify disclaimer line in README.md is exempted and justified interop constant is exempted.
        fs::write(
            src.join("capabilities.rs"),
            "pub fn execute_capability(name: &str) -> bool { name == \"PFRM\" }\n",
        )
        .unwrap();
        fs::remove_file(assets.join("logo.png")).unwrap();
        let sim_ok = similarity_audit_crate(
            &root,
            &SimilarityAuditConfig {
                target_brands: vec!["VendorOS".to_string()],
                forbidden_strings: vec!["PFRM".to_string()],
                forbidden_asset_sha256: vec![],
                allowed_interop_strings: vec!["PFRM".to_string()],
            },
        )
        .unwrap();
        assert!(sim_ok.clean);
        assert_eq!(sim_ok.exempted_interop_hits.len(), 1);

        let _ = fs::remove_dir_all(&root);
    }
}

//! Parallel multi-sample structural and schema inference using `rayon`.

use crate::error::InspectError;
use crate::header::{encode_hex, is_printable_ascii};
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Endianness detected for a candidate length or header scalar.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DetectedEndianness {
    Little,
    Big,
}

/// Candidate length-encoding field inferred by correlating field values against sample sizes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LengthFieldHypothesis {
    pub offset: usize,
    pub width_bytes: usize,
    pub endianness: DetectedEndianness,
    pub relationship: String,
    pub matching_samples: usize,
    pub total_samples: usize,
}

/// Candidate FourCC/TLV container layout discovered at a header boundary.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TlvLayoutHypothesis {
    pub start_offset: usize,
    pub length_endianness: DetectedEndianness,
    pub observed_tags: Vec<String>,
    pub clean_eof_samples: usize,
    pub total_samples: usize,
}

/// Summary of schema inference across multiple fixture samples.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SchemaInferenceReport {
    pub sample_count: usize,
    pub min_size: usize,
    pub max_size: usize,
    pub common_prefix_len: usize,
    pub common_prefix_hex: String,
    pub common_prefix_ascii: String,
    pub invariant_offsets: Vec<usize>,
    pub length_hypotheses: Vec<LengthFieldHypothesis>,
    pub tlv_hypotheses: Vec<TlvLayoutHypothesis>,
}

/// Reads multiple fixture files in parallel using `rayon` and infers structural schema hints.
pub fn infer_schema_from_files<P: AsRef<Path> + Sync>(
    paths: &[P],
) -> Result<SchemaInferenceReport, InspectError> {
    if paths.is_empty() {
        return Err(InspectError::InvalidParameter(
            "at least one sample file is required for schema inference".to_string(),
        ));
    }

    let loaded: Vec<Vec<u8>> = paths
        .par_iter()
        .map(|p| fs::read(p.as_ref()))
        .collect::<Result<Vec<_>, _>>()?;

    let refs: Vec<&[u8]> = loaded.iter().map(Vec::as_slice).collect();
    infer_schema_from_slices(&refs)
}

/// Infers common headers, invariant masks, length fields, and FourCC+u32 TLV chains from byte slices.
pub fn infer_schema_from_slices(samples: &[&[u8]]) -> Result<SchemaInferenceReport, InspectError> {
    if samples.is_empty() {
        return Err(InspectError::InvalidParameter(
            "at least one sample slice is required for schema inference".to_string(),
        ));
    }

    let min_size = samples.iter().map(|s| s.len()).min().unwrap_or(0);
    let max_size = samples.iter().map(|s| s.len()).max().unwrap_or(0);

    // Scan the entire shared overlap [0..min_size] rather than capping at 64 bytes.
    let invariant_offsets: Vec<usize> = (0..min_size)
        .filter(|&idx| {
            let first = samples[0][idx];
            samples.iter().all(|s| s[idx] == first)
        })
        .collect();

    let mut common_prefix_len = 0usize;
    for idx in 0..min_size {
        let first = samples[0][idx];
        if samples.iter().all(|s| s[idx] == first) {
            common_prefix_len += 1;
        } else {
            break;
        }
    }

    // Cap serialized prefix preview at 4096 bytes while keeping `common_prefix_len` exact.
    let prefix_bytes = &samples[0][..common_prefix_len.min(4096)];
    let common_prefix_hex = encode_hex(prefix_bytes);
    let common_prefix_ascii = prefix_bytes
        .iter()
        .map(|&b| if is_printable_ascii(b) { b as char } else { '.' })
        .collect();

    // Header/container heuristic scan limits (experimental: verify via diff + read).
    let length_hypotheses = detect_length_fields(samples, min_size.min(4096));
    let tlv_hypotheses = detect_tlv_layouts(samples, min_size.min(512));

    Ok(SchemaInferenceReport {
        sample_count: samples.len(),
        min_size,
        max_size,
        common_prefix_len,
        common_prefix_hex,
        common_prefix_ascii,
        invariant_offsets,
        length_hypotheses,
        tlv_hypotheses,
    })
}

fn detect_length_fields(samples: &[&[u8]], header_limit: usize) -> Vec<LengthFieldHypothesis> {
    let mut hypotheses = Vec::new();
    let n = samples.len();

    for offset in (0..header_limit.saturating_sub(3)).step_by(2) {
        let mut le_total = 0usize;
        let mut be_total = 0usize;
        let mut le_tail = 0usize;
        let mut be_tail = 0usize;

        for s in samples {
            let chunk = [s[offset], s[offset + 1], s[offset + 2], s[offset + 3]];
            let val_le = u32::from_le_bytes(chunk) as usize;
            let val_be = u32::from_be_bytes(chunk) as usize;
            if val_le == s.len() {
                le_total += 1;
            }
            if val_be == s.len() {
                be_total += 1;
            }
            if val_le + offset + 4 == s.len() {
                le_tail += 1;
            }
            if val_be + offset + 4 == s.len() {
                be_tail += 1;
            }
        }

        for (count, endianness, relationship) in [
            (le_total, DetectedEndianness::Little, "equals_total_size"),
            (be_total, DetectedEndianness::Big, "equals_total_size"),
            (
                le_tail,
                DetectedEndianness::Little,
                "equals_remaining_payload_after_field",
            ),
            (
                be_tail,
                DetectedEndianness::Big,
                "equals_remaining_payload_after_field",
            ),
        ] {
            if count == n {
                hypotheses.push(LengthFieldHypothesis {
                    offset,
                    width_bytes: 4,
                    endianness,
                    relationship: relationship.to_string(),
                    matching_samples: count,
                    total_samples: n,
                });
            }
        }
    }

    hypotheses
}

fn detect_tlv_layouts(samples: &[&[u8]], max_start: usize) -> Vec<TlvLayoutHypothesis> {
    let mut hypotheses = Vec::new();
    let candidate_starts: Vec<usize> = (4..=max_start).step_by(4).collect();

    for start in candidate_starts {
        for endianness in [DetectedEndianness::Little, DetectedEndianness::Big] {
            let mut clean_count = 0usize;
            let mut observed_tags = Vec::new();

            for sample in samples {
                if let Some(tags) = walk_fourcc_tlv(sample, start, endianness) {
                    if !tags.is_empty() {
                        clean_count += 1;
                        for tag in tags {
                            if !observed_tags.contains(&tag) {
                                observed_tags.push(tag);
                            }
                        }
                    }
                }
            }

            if clean_count == samples.len() && !observed_tags.is_empty() {
                hypotheses.push(TlvLayoutHypothesis {
                    start_offset: start,
                    length_endianness: endianness,
                    observed_tags,
                    clean_eof_samples: clean_count,
                    total_samples: samples.len(),
                });
            }
        }
    }

    hypotheses
}

fn walk_fourcc_tlv(
    data: &[u8],
    start: usize,
    endianness: DetectedEndianness,
) -> Option<Vec<String>> {
    if start >= data.len() {
        return None;
    }

    let mut pos = start;
    let mut tags = Vec::new();

    while pos < data.len() {
        if pos + 8 > data.len() {
            return None;
        }
        let tag_bytes = &data[pos..pos + 4];
        if !tag_bytes
            .iter()
            .all(|&b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-' || b == b' ')
        {
            return None;
        }
        let tag = String::from_utf8_lossy(tag_bytes).to_string();
        let len_arr = [data[pos + 4], data[pos + 5], data[pos + 6], data[pos + 7]];
        let payload_len = match endianness {
            DetectedEndianness::Little => u32::from_le_bytes(len_arr) as usize,
            DetectedEndianness::Big => u32::from_be_bytes(len_arr) as usize,
        };
        let next = pos.checked_add(8)?.checked_add(payload_len)?;
        if next > data.len() {
            return None;
        }
        tags.push(tag);
        pos = next;
        if tags.len() > 4096 {
            return None;
        }
    }

    Some(tags)
}

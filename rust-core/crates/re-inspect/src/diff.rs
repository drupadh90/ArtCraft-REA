//! Byte-level and region-level differential analysis with candidate scalar interpretation.

use crate::error::InspectError;
use crate::header::encode_hex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Candidate integer decoding of a differing 1/2/4/8-byte window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScalarDelta {
    pub width_bytes: usize,
    pub endianness: String,
    pub left_value: u64,
    pub right_value: u64,
}

/// Contiguous byte region where two buffers diverge (including trailing size extensions).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffRegion {
    pub offset: usize,
    pub length: usize,
    pub left_length: usize,
    pub right_length: usize,
    pub left_hex: String,
    pub right_hex: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scalar_candidates: Vec<ScalarDelta>,
}

/// Result of comparing two byte sequences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ByteDiffReport {
    pub left_size: usize,
    pub right_size: usize,
    pub size_delta: isize,
    pub common_prefix_len: usize,
    pub differing_bytes_in_overlap: usize,
    pub total_differing_bytes: usize,
    pub similarity_ratio: f64,
    pub regions: Vec<DiffRegion>,
    pub truncated_regions: bool,
}

/// Diffs two files on disk.
pub fn diff_files(
    left_path: impl AsRef<Path>,
    right_path: impl AsRef<Path>,
    max_regions: usize,
) -> Result<ByteDiffReport, InspectError> {
    let left = fs::read(left_path)?;
    let right = fs::read(right_path)?;
    Ok(diff_bytes(&left, &right, max_regions))
}

/// Diffs two byte slices, grouping adjacent mismatches and trailing extensions into `DiffRegion` spans.
pub fn diff_bytes(left: &[u8], right: &[u8], max_regions: usize) -> ByteDiffReport {
    let overlap = left.len().min(right.len());
    let max_len = left.len().max(right.len());

    let common_prefix_len = left
        .iter()
        .zip(right.iter())
        .take_while(|(a, b)| a == b)
        .count();

    let mut differing_bytes_in_overlap = 0usize;
    let mut regions = Vec::new();
    let mut truncated_regions = false;
    let mut region_start: Option<usize> = None;

    for idx in 0..overlap {
        if left[idx] != right[idx] {
            differing_bytes_in_overlap += 1;
            if region_start.is_none() {
                region_start = Some(idx);
            }
        } else if let Some(start) = region_start.take() {
            if regions.len() < max_regions {
                regions.push(build_overlap_region(start, idx, left, right));
            } else {
                truncated_regions = true;
            }
        }
    }

    if let Some(start) = region_start {
        if regions.len() < max_regions {
            regions.push(build_overlap_region(start, overlap, left, right));
        } else {
            truncated_regions = true;
        }
    }

    // Record trailing bytes when one sample is longer than the other.
    if left.len() != right.len() {
        if regions.len() < max_regions {
            let tail_left = &left[overlap..];
            let tail_right = &right[overlap..];
            let tail_len = tail_left.len().max(tail_right.len());
            regions.push(DiffRegion {
                offset: overlap,
                length: tail_len,
                left_length: tail_left.len(),
                right_length: tail_right.len(),
                left_hex: encode_hex(&tail_left[..tail_left.len().min(32)]),
                right_hex: encode_hex(&tail_right[..tail_right.len().min(32)]),
                scalar_candidates: Vec::new(),
            });
        } else {
            truncated_regions = true;
        }
    }

    let total_differing_bytes = differing_bytes_in_overlap + (max_len - overlap);
    let matching_bytes = overlap.saturating_sub(differing_bytes_in_overlap);
    let similarity_ratio = if max_len == 0 {
        1.0
    } else {
        ((matching_bytes as f64 / max_len as f64) * 10_000.0).round() / 10_000.0
    };

    ByteDiffReport {
        left_size: left.len(),
        right_size: right.len(),
        size_delta: right.len() as isize - left.len() as isize,
        common_prefix_len,
        differing_bytes_in_overlap,
        total_differing_bytes,
        similarity_ratio,
        regions,
        truncated_regions,
    }
}

fn build_overlap_region(start: usize, end: usize, left: &[u8], right: &[u8]) -> DiffRegion {
    let len = end - start;
    let preview_end = end.min(start + 32);
    let scalar_candidates = interpret_scalars(start, len, left, right);

    DiffRegion {
        offset: start,
        length: len,
        left_length: len,
        right_length: len,
        left_hex: encode_hex(&left[start..preview_end]),
        right_hex: encode_hex(&right[start..preview_end]),
        scalar_candidates,
    }
}

fn interpret_scalars(start: usize, len: usize, left: &[u8], right: &[u8]) -> Vec<ScalarDelta> {
    let mut out = Vec::new();
    let l = &left[start..];
    let r = &right[start..];

    if len == 1 {
        out.push(ScalarDelta {
            width_bytes: 1,
            endianness: "none".to_string(),
            left_value: u64::from(l[0]),
            right_value: u64::from(r[0]),
        });
    }
    if len <= 2 && l.len() >= 2 && r.len() >= 2 {
        out.push(ScalarDelta {
            width_bytes: 2,
            endianness: "little".to_string(),
            left_value: u64::from(u16::from_le_bytes([l[0], l[1]])),
            right_value: u64::from(u16::from_le_bytes([r[0], r[1]])),
        });
        out.push(ScalarDelta {
            width_bytes: 2,
            endianness: "big".to_string(),
            left_value: u64::from(u16::from_be_bytes([l[0], l[1]])),
            right_value: u64::from(u16::from_be_bytes([r[0], r[1]])),
        });
    }
    if len <= 4 && l.len() >= 4 && r.len() >= 4 {
        let la = [l[0], l[1], l[2], l[3]];
        let ra = [r[0], r[1], r[2], r[3]];
        out.push(ScalarDelta {
            width_bytes: 4,
            endianness: "little".to_string(),
            left_value: u64::from(u32::from_le_bytes(la)),
            right_value: u64::from(u32::from_le_bytes(ra)),
        });
        out.push(ScalarDelta {
            width_bytes: 4,
            endianness: "big".to_string(),
            left_value: u64::from(u32::from_be_bytes(la)),
            right_value: u64::from(u32::from_be_bytes(ra)),
        });
    }
    if len <= 8 && l.len() >= 8 && r.len() >= 8 {
        let mut la = [0u8; 8];
        let mut ra = [0u8; 8];
        la.copy_from_slice(&l[..8]);
        ra.copy_from_slice(&r[..8]);
        out.push(ScalarDelta {
            width_bytes: 8,
            endianness: "little".to_string(),
            left_value: u64::from_le_bytes(la),
            right_value: u64::from_le_bytes(ra),
        });
        out.push(ScalarDelta {
            width_bytes: 8,
            endianness: "big".to_string(),
            left_value: u64::from_be_bytes(la),
            right_value: u64::from_be_bytes(ra),
        });
    }

    out
}

//! Byte-level structural diffing between two binary or text artifacts.

use crate::error::InspectError;
use crate::header::encode_hex;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;

/// Contiguous byte region where two buffers diverge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffRegion {
    pub offset: usize,
    pub length: usize,
    pub left_hex: String,
    pub right_hex: String,
}

/// Result of comparing two byte sequences.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ByteDiffReport {
    pub left_size: usize,
    pub right_size: usize,
    pub size_delta: isize,
    pub common_prefix_len: usize,
    pub differing_bytes_in_overlap: usize,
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

/// Diffs two byte slices, grouping adjacent mismatches into `DiffRegion` spans.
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
                regions.push(build_region(start, idx, left, right));
            } else {
                truncated_regions = true;
            }
        }
    }

    if let Some(start) = region_start {
        if regions.len() < max_regions {
            regions.push(build_region(start, overlap, left, right));
        } else {
            truncated_regions = true;
        }
    }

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
        similarity_ratio,
        regions,
        truncated_regions,
    }
}

fn build_region(start: usize, end: usize, left: &[u8], right: &[u8]) -> DiffRegion {
    let preview_end = end.min(start + 32);
    DiffRegion {
        offset: start,
        length: end - start,
        left_hex: encode_hex(&left[start..preview_end]),
        right_hex: encode_hex(&right[start..preview_end]),
    }
}

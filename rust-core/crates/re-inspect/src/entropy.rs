//! Parallel Shannon entropy analysis and byte-distribution heuristics using `rayon`.

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

/// Coarse structural classification inferred from byte entropy and character distribution.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentClassification {
    Empty,
    SparsePadding,
    Plaintext,
    StructuredBinary,
    CompressedOrEncrypted,
}

/// Per-chunk entropy measurement.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChunkEntropy {
    pub chunk_index: usize,
    pub offset: usize,
    pub length: usize,
    pub entropy_bits: f64,
}

/// Summary of byte distribution across an artifact.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EntropySummary {
    pub overall_entropy: f64,
    pub printable_ascii_ratio: f64,
    pub null_byte_ratio: f64,
    pub unique_byte_values: usize,
    pub classification: ContentClassification,
    pub chunk_entropies: Vec<ChunkEntropy>,
}

/// Computes Shannon entropy in bits per byte (range `0.0..=8.0`).
pub fn shannon_entropy(data: &[u8]) -> f64 {
    if data.is_empty() {
        return 0.0;
    }
    let mut counts = [0u64; 256];
    for &byte in data {
        counts[byte as usize] += 1;
    }
    let len = data.len() as f64;
    let mut entropy = 0.0;
    for &count in &counts {
        if count > 0 {
            let p = count as f64 / len;
            entropy -= p * p.log2();
        }
    }
    (entropy * 10_000.0).round() / 10_000.0
}

/// Analyzes overall distribution and computes per-chunk entropies in parallel with `rayon`.
pub fn analyze_entropy_parallel(data: &[u8], chunk_size: usize) -> EntropySummary {
    if data.is_empty() {
        return EntropySummary {
            overall_entropy: 0.0,
            printable_ascii_ratio: 0.0,
            null_byte_ratio: 0.0,
            unique_byte_values: 0,
            classification: ContentClassification::Empty,
            chunk_entropies: Vec::new(),
        };
    }

    let safe_chunk_size = chunk_size.max(64);
    let mut counts = [0u64; 256];
    let mut printable = 0u64;
    let mut nulls = 0u64;

    for &b in data {
        counts[b as usize] += 1;
        if b == 0 {
            nulls += 1;
        }
        if matches!(b, 0x20..=0x7e | b'\n' | b'\r' | b'\t') {
            printable += 1;
        }
    }

    let unique_byte_values = counts.iter().filter(|&&c| c > 0).count();
    let total = data.len() as f64;
    let printable_ascii_ratio = ((printable as f64 / total) * 10_000.0).round() / 10_000.0;
    let null_byte_ratio = ((nulls as f64 / total) * 10_000.0).round() / 10_000.0;
    let overall_entropy = shannon_entropy(data);

    let chunk_entropies: Vec<ChunkEntropy> = data
        .par_chunks(safe_chunk_size)
        .enumerate()
        .map(|(idx, chunk)| ChunkEntropy {
            chunk_index: idx,
            offset: idx * safe_chunk_size,
            length: chunk.len(),
            entropy_bits: shannon_entropy(chunk),
        })
        .collect();

    let classification = classify(overall_entropy, printable_ascii_ratio, null_byte_ratio);

    EntropySummary {
        overall_entropy,
        printable_ascii_ratio,
        null_byte_ratio,
        unique_byte_values,
        classification,
        chunk_entropies,
    }
}

fn classify(entropy: f64, printable_ratio: f64, null_ratio: f64) -> ContentClassification {
    if null_ratio > 0.70 && entropy < 2.0 {
        ContentClassification::SparsePadding
    } else if printable_ratio >= 0.85 && entropy <= 6.2 {
        ContentClassification::Plaintext
    } else if entropy >= 7.35 {
        ContentClassification::CompressedOrEncrypted
    } else {
        ContentClassification::StructuredBinary
    }
}

//! Sequential vs `rayon` parallel scan throughput micro-benchmark.

use crate::entropy::shannon_entropy;
use crate::error::InspectError;
use rayon::prelude::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::Path;
use std::time::Instant;

/// Throughput report comparing sequential and parallel chunk scanning.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BenchmarkReport {
    pub input_bytes: usize,
    pub iterations: usize,
    pub total_bytes_scanned: usize,
    pub sequential_ms: f64,
    pub parallel_ms: f64,
    pub sequential_mb_per_sec: f64,
    pub parallel_mb_per_sec: f64,
    pub checksum_acc: u64,
}

/// Benchmarks file scanning throughput across `iterations` repetitions.
pub fn benchmark_file(
    path: impl AsRef<Path>,
    iterations: usize,
) -> Result<BenchmarkReport, InspectError> {
    if iterations == 0 {
        return Err(InspectError::InvalidParameter(
            "iterations must be >= 1".to_string(),
        ));
    }
    let data = fs::read(path)?;
    Ok(benchmark_bytes(&data, iterations))
}

/// Measures sequential vs `rayon` parallel chunk entropy scanning throughput.
pub fn benchmark_bytes(data: &[u8], iterations: usize) -> BenchmarkReport {
    let iters = iterations.max(1);
    let chunk_size = 4096usize;
    let total_bytes_scanned = data.len().saturating_mul(iters);

    let seq_start = Instant::now();
    let mut seq_acc = 0u64;
    for _ in 0..iters {
        for chunk in data.chunks(chunk_size) {
            seq_acc = seq_acc.wrapping_add((shannon_entropy(chunk) * 1000.0) as u64);
        }
    }
    let seq_elapsed = seq_start.elapsed().as_secs_f64();

    let par_start = Instant::now();
    let mut par_acc = 0u64;
    for _ in 0..iters {
        let sum: u64 = data
            .par_chunks(chunk_size)
            .map(|chunk| (shannon_entropy(chunk) * 1000.0) as u64)
            .sum();
        par_acc = par_acc.wrapping_add(sum);
    }
    let par_elapsed = par_start.elapsed().as_secs_f64();

    let mb_scanned = total_bytes_scanned as f64 / (1024.0 * 1024.0);
    let seq_mb_per_sec = if seq_elapsed > 0.0 {
        round2(mb_scanned / seq_elapsed)
    } else {
        0.0
    };
    let par_mb_per_sec = if par_elapsed > 0.0 {
        round2(mb_scanned / par_elapsed)
    } else {
        0.0
    };

    BenchmarkReport {
        input_bytes: data.len(),
        iterations: iters,
        total_bytes_scanned,
        sequential_ms: round2(seq_elapsed * 1000.0),
        parallel_ms: round2(par_elapsed * 1000.0),
        sequential_mb_per_sec: seq_mb_per_sec,
        parallel_mb_per_sec: par_mb_per_sec,
        checksum_acc: seq_acc ^ par_acc,
    }
}

fn round2(val: f64) -> f64 {
    (val * 100.0).round() / 100.0
}

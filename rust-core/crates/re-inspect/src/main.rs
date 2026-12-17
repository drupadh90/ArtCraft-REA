//! CLI wrapper for `re-inspect`.

use re_inspect::audit::{audit_rust_crate, similarity_audit_crate, SimilarityAuditConfig};
use re_inspect::bench::benchmark_file;
use re_inspect::diff::diff_files;
use re_inspect::header::{read_value_at, OffsetReadKind};
use re_inspect::scanner::{scan_ascii_pattern, scan_chunks, scan_pattern};
use re_inspect::schema::{infer_schema_from_files, DetectedEndianness};
use re_inspect::{inspect_file, InspectOptions};
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process;

fn main() {
    if let Err(err) = run() {
        eprintln!("error: {err}");
        process::exit(1);
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || args[0] == "--help" || args[0] == "-h" {
        print_usage();
        return Ok(());
    }

    let subcmd = args[0].as_str();
    let rest = &args[1..];

    match subcmd {
        "inspect" => cmd_inspect(rest),
        "read" => cmd_read(rest),
        "scan" => cmd_scan(rest),
        "infer" => cmd_infer(rest),
        "diff" => cmd_diff(rest),
        "bench" => cmd_bench(rest),
        "audit-crate" => cmd_audit_crate(rest),
        "similarity-audit" => cmd_similarity_audit(rest),
        other => Err(format!("unknown subcommand '{other}'. Run with --help").into()),
    }
}

fn print_usage() {
    println!(
        "\
re-inspect — Safe read-only binary & structure inspection engine

USAGE:
  re-inspect inspect --input <file> [--chunk-size 4096] [--min-string 3] [--hex-bytes 64] [--out <json>]
  re-inspect read --input <file> --offset <n> --type <u8|u16le|u16be|u32le|u32be|u64le|u64be|cstr|lp_u8|lp_u16le|lp_u16be|lp_u32le|lp_u32be|bytes:N> [--max-str 256] [--out <json>]
  re-inspect scan --input <file> (--pattern <hex|ascii:text> | --ascii <text> | --chunks-from <offset> [--endian little|big]) [--max-hits 64] [--out <json>]
  re-inspect infer --inputs <file1> [<file2> ...] [--dir <directory>] [--out <json>]   (note: length_hypotheses/tlv_hypotheses are experimental heuristics; common_prefix_len and invariant_offsets are exact over 0..min_size)
  re-inspect diff --left <file1> --right <file2> [--max-regions 64] [--out <json>]
  re-inspect bench --input <file> [--iterations 10] [--out <json>]
  re-inspect audit-crate --dir <crate_dir> [--out <json>]
  re-inspect similarity-audit --dir <crate_dir> [--brand <name>...] [--target-string <text>...] [--target-strings-file <path>] [--forbidden-hash <sha256>...] [--allow-interop <text>...] [--out <json>]"
    );
}

fn cmd_inspect(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let input = require_arg(args, "--input")?;
    let mut opts = InspectOptions::default();
    if let Some(chunk) = optional_arg(args, "--chunk-size") {
        opts.chunk_size = chunk.parse()?;
    }
    if let Some(min_s) = optional_arg(args, "--min-string") {
        opts.min_string_len = min_s.parse()?;
    }
    if let Some(hex_b) = optional_arg(args, "--hex-bytes") {
        opts.hex_head_bytes = hex_b.parse()?;
    }

    let packet = inspect_file(input, opts)?;
    write_or_print(&packet, optional_arg(args, "--out").as_deref())
}

fn cmd_read(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let input = require_arg(args, "--input")?;
    let offset: usize = require_arg(args, "--offset")?.parse()?;
    let kind: OffsetReadKind = require_arg(args, "--type")?.parse()?;
    let max_str_len: usize = optional_arg(args, "--max-str")
        .map(|s| s.parse())
        .transpose()?
        .unwrap_or(256);

    let data = fs::read(input)?;
    let result = read_value_at(&data, offset, kind, max_str_len)?;
    write_or_print(&result, optional_arg(args, "--out").as_deref())
}

fn cmd_scan(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let input = require_arg(args, "--input")?;
    let data = fs::read(input)?;
    let out = optional_arg(args, "--out");
    let max_hits = optional_arg(args, "--max-hits")
        .map(|s| s.parse::<usize>())
        .transpose()?
        .unwrap_or(64);

    if let Some(pattern) = optional_arg(args, "--pattern") {
        let report = scan_pattern(&data, &pattern, max_hits)?;
        return write_or_print(&report, out.as_deref());
    }
    if let Some(ascii) = optional_arg(args, "--ascii") {
        let report = scan_ascii_pattern(&data, &ascii, max_hits)?;
        return write_or_print(&report, out.as_deref());
    }
    if let Some(start_str) = optional_arg(args, "--chunks-from") {
        let start_offset: usize = start_str.parse()?;
        let endianness = match optional_arg(args, "--endian")
            .unwrap_or_else(|| "little".to_string())
            .to_ascii_lowercase()
            .as_str()
        {
            "little" | "le" => DetectedEndianness::Little,
            "big" | "be" => DetectedEndianness::Big,
            other => return Err(format!("invalid --endian '{other}'").into()),
        };
        let report = scan_chunks(&data, start_offset, endianness)?;
        return write_or_print(&report, out.as_deref());
    }

    Err("provide one of --pattern <hex>, --ascii <text>, or --chunks-from <offset>".into())
}

fn cmd_infer(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let mut paths: Vec<PathBuf> = collect_multi_after(args, "--inputs")
        .into_iter()
        .map(PathBuf::from)
        .collect();

    if let Some(dir) = optional_arg(args, "--dir") {
        for entry in fs::read_dir(dir)? {
            let entry = entry?;
            if entry.file_type()?.is_file() {
                paths.push(entry.path());
            }
        }
        paths.sort();
    }

    if paths.is_empty() {
        return Err("provide --inputs <file...> or --dir <directory>".into());
    }

    let report = infer_schema_from_files(&paths)?;
    write_or_print(&report, optional_arg(args, "--out").as_deref())
}

fn cmd_diff(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let left = require_arg(args, "--left")?;
    let right = require_arg(args, "--right")?;
    let max_regions = optional_arg(args, "--max-regions")
        .map(|s| s.parse::<usize>())
        .transpose()?
        .unwrap_or(64);

    let report = diff_files(left, right, max_regions)?;
    write_or_print(&report, optional_arg(args, "--out").as_deref())
}

fn cmd_bench(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let input = require_arg(args, "--input")?;
    let iterations = optional_arg(args, "--iterations")
        .map(|s| s.parse::<usize>())
        .transpose()?
        .unwrap_or(10);

    let report = benchmark_file(input, iterations)?;
    write_or_print(&report, optional_arg(args, "--out").as_deref())
}

fn cmd_audit_crate(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let dir = require_arg(args, "--dir")?;
    let report = audit_rust_crate(dir)?;
    write_or_print(&report, optional_arg(args, "--out").as_deref())?;
    if !report.clean {
        process::exit(2);
    }
    Ok(())
}

fn cmd_similarity_audit(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let dir = require_arg(args, "--dir")?;
    let mut forbidden_strings = collect_multi_after(args, "--target-string");
    if let Some(file_path) = optional_arg(args, "--target-strings-file") {
        let raw = fs::read_to_string(file_path)?;
        for line in raw.lines() {
            let trimmed = line.trim();
            if !trimmed.is_empty() && !trimmed.starts_with('#') {
                forbidden_strings.push(trimmed.to_string());
            }
        }
    }
    let config = SimilarityAuditConfig {
        target_brands: collect_multi_after(args, "--brand"),
        forbidden_strings,
        forbidden_asset_sha256: collect_multi_after(args, "--forbidden-hash"),
        allowed_interop_strings: collect_multi_after(args, "--allow-interop"),
    };
    let report = similarity_audit_crate(dir, &config)?;
    write_or_print(&report, optional_arg(args, "--out").as_deref())?;
    if !report.clean {
        process::exit(2);
    }
    Ok(())
}

fn write_or_print<T: serde::Serialize>(
    value: &T,
    out: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    let json = serde_json::to_string_pretty(value)?;
    if let Some(path) = out {
        if let Some(parent) = std::path::Path::new(path).parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(path, format!("{json}\n"))?;
    }
    println!("{json}");
    Ok(())
}

fn optional_arg(args: &[String], flag: &str) -> Option<String> {
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == flag {
            return iter.next().cloned();
        }
    }
    None
}

fn require_arg(args: &[String], flag: &str) -> Result<String, Box<dyn std::error::Error>> {
    optional_arg(args, flag).ok_or_else(|| format!("missing required flag {flag}").into())
}

fn collect_multi_after(args: &[String], flag: &str) -> Vec<String> {
    let mut collected = Vec::new();
    let mut idx = 0usize;
    while idx < args.len() {
        if args[idx] == flag {
            idx += 1;
            while idx < args.len() && !args[idx].starts_with("--") {
                collected.push(args[idx].clone());
                idx += 1;
            }
        } else {
            idx += 1;
        }
    }
    collected
}

//! CLI wrapper for `re-inspect`.

use re_inspect::bench::benchmark_file;
use re_inspect::diff::diff_files;
use re_inspect::schema::infer_schema_from_files;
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
        "infer" => cmd_infer(rest),
        "diff" => cmd_diff(rest),
        "bench" => cmd_bench(rest),
        other => Err(format!("unknown subcommand '{other}'. Run with --help").into()),
    }
}

fn print_usage() {
    println!(
        "\
re-inspect — Safe read-only binary & structure inspection engine

USAGE:
  re-inspect inspect --input <file> [--chunk-size 4096] [--min-string 4] [--hex-bytes 64] [--out <json>]
  re-inspect infer --inputs <file1> [<file2> ...] [--dir <directory>] [--out <json>]
  re-inspect diff --left <file1> --right <file2> [--max-regions 64] [--out <json>]
  re-inspect bench --input <file> [--iterations 10] [--out <json>]"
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

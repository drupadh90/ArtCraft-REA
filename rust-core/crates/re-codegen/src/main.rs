//! CLI wrapper for `re-codegen`.

use re_codegen::generate_crate;
use re_codegen::spec::SpecManifest;
use re_evidence::EvidenceLedger;
use std::env;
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
        "validate-spec" => cmd_validate(rest),
        "generate" => cmd_generate(rest),
        other => Err(format!("unknown subcommand '{other}'. Run with --help").into()),
    }
}

fn print_usage() {
    println!(
        "\
re-codegen — Clean-room Rust crate generator from verified SpecManifest files

USAGE:
  re-codegen validate-spec --spec <spec.json> [--ledger <evidence.json>]
  re-codegen generate --spec <spec.json> --out <target_dir> [--ledger <evidence.json>] [--force]"
    );
}

fn cmd_validate(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let spec_path = require_arg(args, "--spec")?;
    let spec = SpecManifest::load(spec_path)?;
    let ledger = optional_arg(args, "--ledger")
        .map(EvidenceLedger::load)
        .transpose()?;

    let report = spec.validate(ledger.as_ref());
    println!("{}", serde_json::to_string_pretty(&report)?);
    if !report.valid {
        process::exit(2);
    }
    Ok(())
}

fn cmd_generate(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let spec_path = require_arg(args, "--spec")?;
    let out_dir = require_arg(args, "--out")?;
    let force = has_flag(args, "--force");

    let spec = SpecManifest::load(spec_path)?;
    let ledger = optional_arg(args, "--ledger")
        .map(EvidenceLedger::load)
        .transpose()?;

    let report = generate_crate(&spec, ledger.as_ref(), out_dir, force)?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

fn has_flag(args: &[String], flag: &str) -> bool {
    args.iter().any(|arg| arg == flag)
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

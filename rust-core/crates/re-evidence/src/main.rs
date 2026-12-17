//! CLI wrapper for `re-evidence`.

use re_evidence::{
    merge_ledgers, ByteRange, ConfidenceLevel, EvidenceEntry, EvidenceError, EvidenceLedger,
    ImpactLevel, LimitationEntry, SourceType,
};
use std::env;
use std::fs;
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
        "init" => cmd_init(rest),
        "add" => cmd_add(rest),
        "add-limitation" => cmd_add_limitation(rest),
        "validate" => cmd_validate(rest),
        "snapshot" => cmd_snapshot(rest),
        "diff" => cmd_diff(rest),
        "merge" => cmd_merge(rest),
        "report" => cmd_report(rest),
        other => Err(format!("unknown subcommand '{other}'. Run with --help").into()),
    }
}

fn print_usage() {
    println!(
        "\
re-evidence — Clean-room evidence ledger, falsification gate, diff, & snapshot tool

USAGE:
  re-evidence init --project <name> --domain <domain> --out <ledger.json>
  re-evidence add --ledger <ledger.json> --id <EV-001> --title <text>
                  --source-type <public_spec|black_box_output|binary_fixture|protocol_capture|differential_test|custom_feature>
                  --source-ref <text> [--source-target <name>] --confidence <high|medium|low|unverified>
                  --obs <text> [--obs <text>...] [--falsification <text>]
                  [--unknown <text>...] [--sha256 <hex>]
                  [--offset <u64> --length <u64>] [--tag <tag>...]
  re-evidence add-limitation --ledger <ledger.json> --id <LIM-001> --description <text>
                             --impact <blocking|degraded|cosmetic> --mitigation <text>
                             [--evidence <EV-001>...]
  re-evidence validate --ledger <ledger.json> [--strict]
  re-evidence snapshot --ledger <ledger.json> --out <snapshot.json>
  re-evidence diff --left <old_ledger.json> --right <new_ledger.json> [--out <diff.json>]
  re-evidence merge --ledgers <a.json> [<b.json> ...] --project <name> --domain <domain> --out <merged.json>
  re-evidence report --ledger <ledger.json> [--format markdown|json]"
    );
}

fn cmd_init(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let project = require_arg(args, "--project")?;
    let domain = require_arg(args, "--domain")?;
    let out = require_arg(args, "--out")?;
    let ledger = EvidenceLedger::new(project, domain);
    ledger.save(&out)?;
    println!("{}", serde_json::to_string_pretty(&ledger)?);
    Ok(())
}

fn cmd_add(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let ledger_path = require_arg(args, "--ledger")?;
    let id = require_arg(args, "--id")?;
    let title = require_arg(args, "--title")?;
    let source_type: SourceType = require_arg(args, "--source-type")?.parse()?;
    let source_ref = require_arg(args, "--source-ref")?;
    let source_target = optional_arg(args, "--source-target");
    let confidence: ConfidenceLevel = require_arg(args, "--confidence")?.parse()?;
    let observations = collect_args(args, "--obs");
    if observations.is_empty() {
        return Err("at least one --obs <text> flag is required".into());
    }
    let falsification_check = optional_arg(args, "--falsification");
    let unknowns = collect_args(args, "--unknown");
    let fixture_sha256 = optional_arg(args, "--sha256");
    let tags = collect_args(args, "--tag");

    let byte_range = match (optional_arg(args, "--offset"), optional_arg(args, "--length")) {
        (Some(offset), Some(length)) => Some(ByteRange {
            offset: offset.parse()?,
            length: length.parse()?,
        }),
        (None, None) => None,
        _ => return Err("--offset and --length must be provided together".into()),
    };

    let mut ledger = EvidenceLedger::load(&ledger_path)?;
    ledger.add_entry(EvidenceEntry {
        evidence_id: id,
        title,
        source_type,
        source_ref,
        source_target,
        confidence,
        observations,
        falsification_check,
        unknowns,
        fixture_sha256,
        byte_range,
        tags,
    })?;

    let report = ledger.validate();
    if !report.valid {
        return Err(Box::new(EvidenceError::Validation(report.errors)));
    }

    ledger.save(&ledger_path)?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

fn cmd_add_limitation(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let ledger_path = require_arg(args, "--ledger")?;
    let id = require_arg(args, "--id")?;
    let description = require_arg(args, "--description")?;
    let impact: ImpactLevel = require_arg(args, "--impact")?.parse()?;
    let mitigation = require_arg(args, "--mitigation")?;
    let related_evidence = collect_args(args, "--evidence");

    let mut ledger = EvidenceLedger::load(&ledger_path)?;
    ledger.add_limitation(LimitationEntry {
        limitation_id: id,
        description,
        impact,
        related_evidence,
        mitigation,
    })?;

    let report = ledger.validate();
    if !report.valid {
        return Err(Box::new(EvidenceError::Validation(report.errors)));
    }

    ledger.save(&ledger_path)?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

fn cmd_validate(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let ledger_path = require_arg(args, "--ledger")?;
    let strict = has_flag(args, "--strict");

    let ledger = EvidenceLedger::load(&ledger_path)?;
    let report = ledger.validate();
    println!("{}", serde_json::to_string_pretty(&report)?);

    if !report.valid {
        process::exit(2);
    }
    if strict && !report.strict_ready {
        process::exit(3);
    }
    Ok(())
}

fn cmd_snapshot(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let ledger_path = require_arg(args, "--ledger")?;
    let out = require_arg(args, "--out")?;

    let ledger = EvidenceLedger::load(&ledger_path)?;
    let snap = ledger.snapshot()?;
    if let Some(parent) = std::path::Path::new(&out).parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let json = serde_json::to_string_pretty(&snap)?;
    fs::write(&out, format!("{json}\n"))?;
    println!("{json}");
    Ok(())
}

fn cmd_diff(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let left_path = require_arg(args, "--left")?;
    let right_path = require_arg(args, "--right")?;
    let left = EvidenceLedger::load(left_path)?;
    let right = EvidenceLedger::load(right_path)?;
    let diff = left.diff(&right);
    let json = serde_json::to_string_pretty(&diff)?;

    if let Some(out) = optional_arg(args, "--out") {
        if let Some(parent) = std::path::Path::new(&out).parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(&out, format!("{json}\n"))?;
    }
    println!("{json}");
    Ok(())
}

fn cmd_merge(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let ledger_paths = collect_multi_after(args, "--ledgers");
    if ledger_paths.is_empty() {
        return Err("provide --ledgers <path1> [<path2> ...]".into());
    }
    let project = require_arg(args, "--project")?;
    let domain = require_arg(args, "--domain")?;
    let out = require_arg(args, "--out")?;

    let loaded: Vec<(String, EvidenceLedger)> = ledger_paths
        .iter()
        .map(|p| {
            let l = EvidenceLedger::load(p)?;
            Ok((l.project_name.clone(), l))
        })
        .collect::<Result<Vec<_>, EvidenceError>>()?;

    let refs: Vec<(&str, &EvidenceLedger)> = loaded
        .iter()
        .map(|(name, ledger)| (name.as_str(), ledger))
        .collect();
    let merged = merge_ledgers(&refs, project, domain)?;
    merged.ledger.save(&out)?;
    println!("{}", serde_json::to_string_pretty(&merged)?);
    Ok(())
}

fn cmd_report(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let ledger_path = require_arg(args, "--ledger")?;
    let format = optional_arg(args, "--format").unwrap_or_else(|| "markdown".to_string());
    let ledger = EvidenceLedger::load(&ledger_path)?;

    match format.as_str() {
        "markdown" | "md" => println!("{}", ledger.render_markdown()),
        "json" => println!("{}", serde_json::to_string_pretty(&ledger.canonicalize())?),
        other => return Err(format!("unsupported --format '{other}'").into()),
    }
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

fn collect_args(args: &[String], flag: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut iter = args.iter();
    while let Some(arg) = iter.next() {
        if arg == flag {
            if let Some(val) = iter.next() {
                values.push(val.clone());
            }
        }
    }
    values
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

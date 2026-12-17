//! CLI wrapper for `re-codegen`.

use re_codegen::blend::{blend_specs, BlendInput};
use re_codegen::{generate_crate_with_base, make_relative_path, strip_win_verbatim};
use re_codegen::spec::{
    spec_manifest_json_schema, CrateKind, CustomFeatureSpec, LocalhostPreviewSpec, SpecManifest,
};
use re_evidence::{merge_ledgers, EvidenceLedger};
use std::env;
use std::fs;
use std::path::Path;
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
        "blend" => cmd_blend(rest),
        "schema" => cmd_schema(rest),
        other => Err(format!("unknown subcommand '{other}'. Run with --help").into()),
    }
}

fn print_usage() {
    println!(
        "\
re-codegen — Clean-room Rust crate generator & multi-target blender

USAGE:
  re-codegen validate-spec --spec <spec.json> [--ledger <evidence.json>]
  re-codegen generate --spec <spec.json> --out <target_dir> [--ledger <evidence.json>] [--force]
  re-codegen blend --name <crate> --kind <library|cli|library_and_cli|web_app> --description <text>
                   --source <spec.json>[:cap1,cap2] [--source <spec2.json>[:cap3] ...]
                   [--ledger <a.json> ...] [--custom-features <custom.json>]
                   [--preview-title <title>] [--preview-port <u16>] [--preview-marker <text> ...]
                   --out <blended_spec.json> [--merged-ledger <merged.json>]
  re-codegen schema [--out <spec.schema.json>]"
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

    let spec = SpecManifest::load(&spec_path)?;
    let ledger = optional_arg(args, "--ledger")
        .map(EvidenceLedger::load)
        .transpose()?;

    let spec_base = Path::new(&spec_path).parent();
    let report = generate_crate_with_base(&spec, ledger.as_ref(), out_dir, force, spec_base)?;
    println!("{}", serde_json::to_string_pretty(&report)?);
    Ok(())
}

fn cmd_schema(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let schema = serde_json::to_string_pretty(&spec_manifest_json_schema())?;
    if let Some(out) = optional_arg(args, "--out") {
        if let Some(parent) = Path::new(&out).parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        fs::write(out, format!("{schema}\n"))?;
    }
    println!("{schema}");
    Ok(())
}

fn cmd_blend(args: &[String]) -> Result<(), Box<dyn std::error::Error>> {
    let crate_name = require_arg(args, "--name")?;
    let kind_raw = optional_arg(args, "--kind").unwrap_or_else(|| "web_app".to_string());
    let crate_kind = parse_crate_kind(&kind_raw)?;
    let description = require_arg(args, "--description")?;
    let out_spec = require_arg(args, "--out")?;
    let source_args = collect_args(args, "--source");
    if source_args.is_empty() {
        return Err("at least one --source <spec.json>[:cap1,cap2] is required".into());
    }

    let out_parent_canon = {
        let out_p = Path::new(&out_spec).parent().unwrap_or_else(|| Path::new("."));
        let dir_to_create = if out_p.as_os_str().is_empty() { Path::new(".") } else { out_p };
        fs::create_dir_all(dir_to_create)?;
        fs::canonicalize(dir_to_create)?
    };

    let mut inputs = Vec::with_capacity(source_args.len());
    for (idx, raw) in source_args.iter().enumerate() {
        let (path_str, caps) = parse_source_arg(raw);
        let mut spec = SpecManifest::load(&path_str)?;
        let src_dir = Path::new(&path_str).parent().unwrap_or_else(|| Path::new("."));
        spec.sample_fixtures = spec
            .sample_fixtures
            .into_iter()
            .map(|fix| {
                let p = Path::new(&fix);
                let resolved = if p.is_file() {
                    Some(p.to_path_buf())
                } else if src_dir.join(p).is_file() {
                    Some(src_dir.join(p))
                } else {
                    None
                };
                match resolved.and_then(|r| fs::canonicalize(r).ok()) {
                    Some(canon) => make_relative_path(&out_parent_canon, &canon)
                        .unwrap_or_else(|| strip_win_verbatim(&canon))
                        .replace('\\', "/"),
                    None => fix,
                }
            })
            .collect();
        let source_name = spec.crate_name.clone();
        inputs.push(BlendInput {
            source_name,
            spec_path: Some(path_str),
            spec,
            selected_capabilities: caps,
            include_format: idx == 0,
            include_state_machine: idx == 0,
        });
    }

    let ledger_paths = collect_args(args, "--ledger");
    let mut merged_ledger_sha: Option<String> = None;
    let mut id_maps = None;

    if !ledger_paths.is_empty() {
        if ledger_paths.len() != inputs.len() {
            return Err("when supplying --ledger flags, provide one per --source".into());
        }
        let loaded: Vec<(String, EvidenceLedger)> = ledger_paths
            .iter()
            .zip(inputs.iter())
            .map(|(p, inp)| Ok((inp.source_name.clone(), EvidenceLedger::load(p)?)))
            .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?;
        let refs: Vec<(&str, &EvidenceLedger)> = loaded
            .iter()
            .map(|(name, l)| (name.as_str(), l))
            .collect();
        let merged = merge_ledgers(&refs, &crate_name, "blended-clean-room")?;
        let snap = merged.ledger.snapshot()?;
        merged_ledger_sha = Some(snap.ledger_sha256);
        if let Some(merged_out) = optional_arg(args, "--merged-ledger") {
            merged.ledger.save(&merged_out)?;
        }
        id_maps = Some(merged.id_maps);
    }

    let custom_features = if let Some(custom_path) = optional_arg(args, "--custom-features") {
        let raw = fs::read_to_string(custom_path)?;
        let trimmed = raw.trim_start();
        if trimmed.starts_with('[') {
            serde_json::from_str::<Vec<CustomFeatureSpec>>(&raw)?
        } else {
            vec![serde_json::from_str::<CustomFeatureSpec>(&raw)?]
        }
    } else {
        Vec::new()
    };

    let preview_title = optional_arg(args, "--preview-title");
    let preview_port = optional_arg(args, "--preview-port")
        .map(|s| s.parse::<u16>())
        .transpose()?;
    let preview_markers = collect_args(args, "--preview-marker");

    let preview = if preview_title.is_some()
        || preview_port.is_some()
        || !preview_markers.is_empty()
        || crate_kind == CrateKind::WebApp
    {
        Some(LocalhostPreviewSpec {
            host: "127.0.0.1".to_string(),
            port: preview_port.unwrap_or(8787),
            title: preview_title.unwrap_or_else(|| format!("{crate_name} Localhost Preview")),
            ui_theme: Some("clean-room-dark".to_string()),
            expected_ui_markers: preview_markers,
        })
    } else {
        None
    };

    let blended = blend_specs(
        &inputs,
        &custom_features,
        crate_name,
        crate_kind,
        description,
        preview,
        id_maps.as_deref(),
        merged_ledger_sha,
    )?;

    if let Some(parent) = Path::new(&out_spec).parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }
    let json = serde_json::to_string_pretty(&blended)?;
    fs::write(&out_spec, format!("{json}\n"))?;
    println!("{json}");
    Ok(())
}

fn parse_crate_kind(raw: &str) -> Result<CrateKind, Box<dyn std::error::Error>> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "library" => Ok(CrateKind::Library),
        "cli" => Ok(CrateKind::Cli),
        "library_and_cli" => Ok(CrateKind::LibraryAndCli),
        "web_app" => Ok(CrateKind::WebApp),
        other => Err(format!("invalid --kind '{other}'").into()),
    }
}

fn parse_source_arg(raw: &str) -> (String, Vec<String>) {
    // Handle Windows drive paths like D:\foo\spec.json:cap1,cap2 safely by checking after index 2.
    let search_from = if raw.len() >= 2 && raw.as_bytes()[1] == b':' {
        2
    } else {
        0
    };
    if let Some(rel_colon) = raw[search_from..].rfind(':') {
        let split_at = search_from + rel_colon;
        let path = raw[..split_at].to_string();
        let caps: Vec<String> = raw[split_at + 1..]
            .split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_string)
            .collect();
        (path, caps)
    } else {
        (raw.to_string(), Vec::new())
    }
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

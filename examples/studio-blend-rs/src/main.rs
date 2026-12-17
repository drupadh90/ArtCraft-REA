//! Zero-telemetry clean-room CLI for `studio-blend-rs`.

use studio_blend_rs::capabilities::{execute_capability, CAPABILITIES, QUARANTINED_UNKNOWNS, ZERO_TELEMETRY};
use studio_blend_rs::custom_features::{execute_custom_feature, CUSTOM_FEATURES};
use studio_blend_rs::format::parse_bytes;
use std::fs;
use studio_blend_rs::server::{serve_blocking, ServerConfig};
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
        println!("{} — Clean-room CLI (zero_telemetry={})", env!("CARGO_PKG_NAME"), ZERO_TELEMETRY);
        println!("USAGE: {} [inspect <file> | verify <file> | capabilities | run-cap <name> [file] | custom-features | run-feature <name> [input] | serve [--port <u16>]]", env!("CARGO_PKG_NAME"));
        return Ok(());
    }

    match args[0].as_str() {
        "capabilities" => {
            for cap in CAPABILITIES {
                println!("{} ({}) -> {:?}", cap.id, cap.name, cap.evidence_ids);
            }
            println!("Quarantined unknowns: {}", QUARANTINED_UNKNOWNS.len());
            Ok(())
        }
        "run-cap" => {
            let name = args.get(1).ok_or("missing <name> argument")?;
            let bytes = if let Some(path) = args.get(2) { fs::read(path)? } else { Vec::new() };
            let res = execute_capability(name, &bytes)?;
            println!("{} ({}): ok={} summary={}", res.id, res.name, res.ok, res.summary);
            Ok(())
        }
        "custom-features" => {
            for feat in CUSTOM_FEATURES {
                println!("{} ({}) -> {}", feat.id, feat.name, feat.description);
            }
            Ok(())
        }
        "run-feature" => {
            let name = args.get(1).ok_or("missing <name> argument")?;
            let input = args.get(2).map(String::as_str).unwrap_or("");
            let res = execute_custom_feature(name, input).ok_or_else(|| format!("unknown custom feature '{name}'"))?;
            println!("{} ({}): status={} summary={} input={}", res.id, res.name, res.status, res.summary, res.input_echo);
            Ok(())
        }
        "serve" => {
            let mut config = ServerConfig::default();
            if let Some(pos) = args.iter().position(|a| a == "--port") {
                let raw = args.get(pos + 1).ok_or("missing port after --port")?;
                config.port = raw.parse()?;
            }
            serve_blocking(config)?;
            Ok(())
        }
        "inspect" | "verify" => {
            let path = args.get(1).ok_or("missing <file> argument")?;
            let data = fs::read(path)?;
            let doc = parse_bytes(&data)?;
            println!("Valid document: {:?}, chunks={}", doc.header, doc.chunks.len());
            Ok(())
        }
        other => Err(format!("unknown command '{other}'").into()),
    }
}

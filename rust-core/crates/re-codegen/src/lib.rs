//! Clean-room Rust crate generator from verified ArtCraft-REA specifications.

pub mod spec;
pub mod template;

use re_evidence::EvidenceLedger;
use serde::{Deserialize, Serialize};
use spec::{CleanRoomSpec, CodegenError, SpecValidationReport};
use std::fs;
use std::path::{Path, PathBuf};
use template::render_crate_files;

/// Result returned after scaffolding a clean-room Rust crate on disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GenerationReport {
    pub crate_name: String,
    pub output_dir: String,
    pub generated_files: Vec<String>,
    pub validation: SpecValidationReport,
}

/// Validates a `CleanRoomSpec` (optionally cross-checking an `EvidenceLedger`) and generates
/// a complete 100% Rust crate in `out_dir`.
pub fn generate_crate(
    spec: &CleanRoomSpec,
    ledger: Option<&EvidenceLedger>,
    out_dir: impl AsRef<Path>,
    force: bool,
) -> Result<GenerationReport, CodegenError> {
    let validation = spec.validate(ledger);
    if !validation.valid {
        return Err(CodegenError::Validation(validation.errors));
    }

    let out_root: PathBuf = out_dir.as_ref().to_path_buf();
    let cargo_toml = out_root.join("Cargo.toml");
    if cargo_toml.exists() && !force {
        return Err(CodegenError::TargetExists(
            cargo_toml.to_string_lossy().to_string(),
        ));
    }

    let magic_bytes = spec
        .resolve_magic_bytes()
        .map_err(|msg| CodegenError::Validation(vec![msg]))?;
    let files = render_crate_files(spec, magic_bytes.as_deref());

    let mut generated_files = Vec::new();
    for (rel_path, content) in files {
        let dest = out_root.join(&rel_path);
        if let Some(parent) = dest.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&dest, content)?;
        generated_files.push(rel_path);
    }

    Ok(GenerationReport {
        crate_name: spec.crate_name.clone(),
        output_dir: out_root.to_string_lossy().to_string(),
        generated_files,
        validation,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use re_evidence::{ConfidenceLevel, EvidenceEntry, SourceType};
    use spec::{
        CapabilitySpec, CleanRoomAttestation, CrateKind, Endianness, FieldKind, FieldSpec,
        FormatSpec, SPEC_SCHEMA_VERSION,
    };
    use std::time::{SystemTime, UNIX_EPOCH};

    fn sample_ledger() -> EvidenceLedger {
        let mut ledger = EvidenceLedger::new("pulseframe", "audio-frame");
        ledger
            .add_entry(EvidenceEntry {
                evidence_id: "EV-001".to_string(),
                title: "Magic header".to_string(),
                source_type: SourceType::BinaryFixture,
                source_ref: "fixtures/sample.pfrm#0..4".to_string(),
                confidence: ConfidenceLevel::Confirmed,
                observations: vec!["ASCII magic 'PFRM'".to_string()],
                unresolved_unknowns: vec![],
                fixture_sha256: None,
                byte_range: None,
                tags: vec![],
            })
            .unwrap();
        ledger
    }

    fn sample_spec() -> CleanRoomSpec {
        CleanRoomSpec {
            spec_version: SPEC_SCHEMA_VERSION.to_string(),
            crate_name: "pulseframe-demo".to_string(),
            crate_kind: CrateKind::LibraryAndCli,
            description: "Clean-room PulseFrame reader".to_string(),
            evidence_ledger_sha256: None,
            required_evidence_ids: vec!["EV-001".to_string()],
            clean_room: CleanRoomAttestation {
                clean_room_only: true,
                no_proprietary_source: true,
                no_drm_bypass: true,
                zero_telemetry: true,
            },
            use_rayon: true,
            format: Some(FormatSpec {
                format_name: "PulseFrame".to_string(),
                magic_ascii: Some("PFRM".to_string()),
                magic_hex: None,
                endianness: Endianness::Little,
                header_fields: vec![FieldSpec {
                    name: "version".to_string(),
                    kind: FieldKind::U16,
                    byte_len: None,
                    expected_const: Some(1),
                    description: "Format version".to_string(),
                    evidence_id: "EV-001".to_string(),
                }],
                has_chunks: true,
            }),
            capabilities: vec![CapabilitySpec {
                id: "CAP-001".to_string(),
                name: "parse_container".to_string(),
                description: "Parses PulseFrame chunks safely".to_string(),
                evidence_ids: vec!["EV-001".to_string()],
                inputs: vec!["&[u8]".to_string()],
                outputs: vec!["Document".to_string()],
                unresolved_unknowns: vec![],
            }],
            unresolved_unknowns: vec!["Optional CRC chunk unverified".to_string()],
        }
    }

    #[test]
    fn rejects_missing_ledger_evidence_reference() {
        let mut spec = sample_spec();
        spec.required_evidence_ids.push("EV-404".to_string());
        let ledger = sample_ledger();
        let report = spec.validate(Some(&ledger));
        assert!(!report.valid);
        assert!(report
            .errors
            .iter()
            .any(|e| e.contains("EV-404") && e.contains("does not exist")));
    }

    #[test]
    fn generates_crate_files_cleanly() {
        let ledger = sample_ledger();
        let spec = sample_spec();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("artcraft-codegen-{nanos}"));

        let report = generate_crate(&spec, Some(&ledger), &temp_dir, true).unwrap();
        assert!(report.generated_files.contains(&"Cargo.toml".to_string()));
        assert!(report.generated_files.contains(&"src/format.rs".to_string()));
        assert!(report.generated_files.contains(&"src/main.rs".to_string()));

        let format_rs = fs::read_to_string(temp_dir.join("src/format.rs")).unwrap();
        assert!(format_rs.contains("pub fn parse_many_parallel"));

        let _ = fs::remove_dir_all(&temp_dir);
    }
}

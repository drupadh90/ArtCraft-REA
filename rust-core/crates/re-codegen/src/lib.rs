//! Clean-room Rust crate generator from verified ArtCraft-REA `SpecManifest` files.

pub mod blend;
pub mod preview_template;
pub mod spec;
pub mod template;

use re_evidence::EvidenceLedger;
use serde::{Deserialize, Serialize};
use spec::{CodegenError, SpecManifest, SpecValidationReport};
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

/// Validates a `SpecManifest` (optionally enforcing confidence gates against an `EvidenceLedger`)
/// and generates a complete 100% Rust crate in `out_dir`.
pub fn generate_crate(
    spec: &SpecManifest,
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
        FlagBitSpec, FormatSpec, StateMachineSpec, TransitionSpec, SPEC_SCHEMA_VERSION,
    };
    use std::time::{SystemTime, UNIX_EPOCH};

    fn sample_ledger(conf: ConfidenceLevel) -> EvidenceLedger {
        let mut ledger = EvidenceLedger::new("pulseframe", "audio-frame");
        ledger
            .add_entry(EvidenceEntry {
                evidence_id: "EV-001".to_string(),
                title: "Magic header".to_string(),
                source_type: SourceType::BinaryFixture,
                source_ref: "fixtures/sample.pfrm#0..8".to_string(),
                source_target: None,
                confidence: conf,
                observations: vec!["ASCII magic 'PFRM'".to_string()],
                falsification_check: Some("Flip magic byte and assert InvalidMagic".to_string()),
                unknowns: if conf.is_verified() {
                    vec![]
                } else {
                    vec!["Needs corroboration".to_string()]
                },
                fixture_sha256: None,
                byte_range: None,
                tags: vec![],
            })
            .unwrap();
        ledger
    }

    fn sample_spec() -> SpecManifest {
        SpecManifest {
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
            blend_sources: vec![],
            format: Some(FormatSpec {
                format_name: "PulseFrame".to_string(),
                magic_ascii: Some("PFRM".to_string()),
                magic_hex: None,
                endianness: Endianness::Little,
                header_fields: vec![
                    FieldSpec {
                        name: "version".to_string(),
                        kind: FieldKind::U16,
                        endianness: None,
                        byte_len: None,
                        expected_const: Some(1),
                        description: "Format version".to_string(),
                        evidence_id: "EV-001".to_string(),
                    },
                    FieldSpec {
                        name: "flags".to_string(),
                        kind: FieldKind::U16,
                        endianness: None,
                        byte_len: None,
                        expected_const: None,
                        description: "Header bitmask".to_string(),
                        evidence_id: "EV-001".to_string(),
                    },
                    FieldSpec {
                        name: "total_bytes".to_string(),
                        kind: FieldKind::U32,
                        endianness: None,
                        byte_len: None,
                        expected_const: None,
                        description: "Declared size".to_string(),
                        evidence_id: "EV-001".to_string(),
                    },
                ],
                has_chunks: true,
                expected_total_size_field: Some("total_bytes".to_string()),
                expected_chunk_count_field: None,
                flag_bits: vec![FlagBitSpec {
                    name: "stereo_96k".to_string(),
                    field_name: "flags".to_string(),
                    bit: 1,
                    description: "Marks 96kHz stereo stream".to_string(),
                    evidence_id: "EV-001".to_string(),
                }],
            }),
            state_machine: Some(StateMachineSpec {
                initial_state: "Empty".to_string(),
                states: vec!["Empty".to_string(), "Parsed".to_string()],
                transitions: vec![TransitionSpec {
                    from_state: "Empty".to_string(),
                    event: "ParseHeader".to_string(),
                    to_state: "Parsed".to_string(),
                    evidence_id: "EV-001".to_string(),
                }],
            }),
            capabilities: vec![CapabilitySpec {
                id: "CAP-001".to_string(),
                name: "parse_container".to_string(),
                description: "Parses PulseFrame chunks safely".to_string(),
                source_target: None,
                evidence_ids: vec!["EV-001".to_string()],
                inputs: vec!["&[u8]".to_string()],
                outputs: vec!["Document".to_string()],
                unknowns: vec![],
            }],
            custom_features: vec![],
            preview: None,
            unknowns: vec!["Optional CRC chunk unverified".to_string()],
        }
    }

    #[test]
    fn rejects_missing_or_low_confidence_ledger_evidence() {
        let mut spec = sample_spec();
        spec.required_evidence_ids.push("EV-404".to_string());
        let ledger = sample_ledger(ConfidenceLevel::High);
        let report = spec.validate(Some(&ledger));
        assert!(!report.valid);
        assert!(report
            .errors
            .iter()
            .any(|e| e.contains("EV-404") && e.contains("does not exist")));

        let low_ledger = sample_ledger(ConfidenceLevel::Low);
        let spec_ok_ids = sample_spec();
        let low_report = spec_ok_ids.validate(Some(&low_ledger));
        assert!(!low_report.valid);
        assert!(low_report
            .errors
            .iter()
            .any(|e| e.contains("EV-001") && e.contains("confidence='low'")));
    }

    #[test]
    fn generates_crate_with_integration_tests_and_state_machine() {
        let ledger = sample_ledger(ConfidenceLevel::High);
        let spec = sample_spec();
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("artcraft-codegen-{nanos}"));

        let report = generate_crate(&spec, Some(&ledger), &temp_dir, true).unwrap();
        assert!(report.generated_files.contains(&"Cargo.toml".to_string()));
        assert!(report.generated_files.contains(&"src/format.rs".to_string()));
        assert!(report
            .generated_files
            .contains(&"src/state_machine.rs".to_string()));
        assert!(report
            .generated_files
            .contains(&"tests/integration_tests.rs".to_string()));

        let format_rs = fs::read_to_string(temp_dir.join("src/format.rs")).unwrap();
        assert!(format_rs.contains("pub fn parse_many_parallel"));
        assert!(format_rs.contains("CleanRoomError::SizeMismatch"));
        assert!(format_rs.contains("pub fn is_stereo_96k"));

        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn blends_two_targets_with_custom_features_and_localhost_preview() {
        use crate::blend::{blend_specs, BlendInput};
        use crate::spec::{CustomFeatureSpec, LocalhostPreviewSpec};

        let spec_a = sample_spec();
        let mut spec_b = sample_spec();
        spec_b.crate_name = "beatgrid-demo".to_string();
        spec_b.format = None;
        spec_b.state_machine = None;
        spec_b.capabilities = vec![CapabilitySpec {
            id: "CAP-BG-1".to_string(),
            name: "snap_tempo_grid".to_string(),
            description: "Aligns markers to detected beat grid".to_string(),
            source_target: None,
            evidence_ids: vec!["EV-001".to_string()],
            inputs: vec!["&[u8]".to_string()],
            outputs: vec!["Vec<u64>".to_string()],
            unknowns: vec![],
        }];

        let custom = vec![CustomFeatureSpec {
            id: "FEAT-001".to_string(),
            name: "loudness_guard".to_string(),
            description: "Normalizes gain peaks safely before export".to_string(),
            route_path: None,
            ui_label: Some("Loudness Guard".to_string()),
            handler_summary: "Clamps headroom to -1.0 dBFS".to_string(),
            inputs: vec!["f32".to_string()],
            outputs: vec!["CustomFeatureOutput".to_string()],
            acceptance_checks: vec!["POST /api/feature/loudness_guard returns 200 OK".to_string()],
        }];

        let preview = LocalhostPreviewSpec {
            host: "127.0.0.1".to_string(),
            port: 8787,
            title: "Blended Studio Preview".to_string(),
            ui_theme: Some("clean-room-dark".to_string()),
            expected_ui_markers: vec!["Loudness Guard".to_string()],
        };

        let blended = blend_specs(
            &[
                BlendInput {
                    source_name: "pulseframe".to_string(),
                    spec_path: None,
                    spec: spec_a,
                    selected_capabilities: vec!["parse_container".to_string()],
                    include_format: true,
                    include_state_machine: true,
                },
                BlendInput {
                    source_name: "beatgrid".to_string(),
                    spec_path: None,
                    spec: spec_b,
                    selected_capabilities: vec!["snap_tempo_grid".to_string()],
                    include_format: false,
                    include_state_machine: false,
                },
            ],
            &custom,
            "studio-blend-demo",
            CrateKind::WebApp,
            "Unified clean-room audio studio with custom loudness guard",
            Some(preview),
            None,
            None,
        )
        .unwrap();

        assert_eq!(blended.capabilities.len(), 2);
        assert_eq!(blended.custom_features.len(), 1);
        assert_eq!(blended.blend_sources.len(), 2);
        assert!(blended.has_localhost_preview());

        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let temp_dir = std::env::temp_dir().join(format!("artcraft-blend-{nanos}"));
        let gen = generate_crate(&blended, None, &temp_dir, true).unwrap();
        assert!(gen.generated_files.contains(&"src/server.rs".to_string()));
        assert!(gen
            .generated_files
            .contains(&"src/custom_features.rs".to_string()));
        let _ = fs::remove_dir_all(&temp_dir);
    }
}

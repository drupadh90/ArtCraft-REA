//! Clean-room Rust crate generator from verified ArtCraft-REA `SpecManifest` files.

pub mod blend;
pub mod preview_template;
pub mod spec;
pub mod template;

use re_evidence::EvidenceLedger;
use serde::{Deserialize, Serialize};
use spec::{CodegenError, SpecManifest, SpecValidationReport};
use std::fs;
use std::path::{Component, Path, PathBuf};
use template::render_crate_files_with_fixtures;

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
    generate_crate_with_base(spec, ledger, out_dir, force, None)
}

/// Generates a complete Rust crate while resolving `spec.sample_fixtures` relative to
/// CWD, `spec_base`, or `out_dir`.
pub fn generate_crate_with_base(
    spec: &SpecManifest,
    ledger: Option<&EvidenceLedger>,
    out_dir: impl AsRef<Path>,
    force: bool,
    spec_base: Option<&Path>,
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

    let resolved_fixtures = resolve_sample_fixtures(&spec.sample_fixtures, &out_root, spec_base)?;

    let magic_bytes = spec
        .resolve_magic_bytes()
        .map_err(|msg| CodegenError::Validation(vec![msg]))?;
    let files = render_crate_files_with_fixtures(spec, magic_bytes.as_deref(), &resolved_fixtures);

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

fn resolve_sample_fixtures(
    fixtures: &[String],
    out_root: &Path,
    spec_base: Option<&Path>,
) -> Result<Vec<String>, CodegenError> {
    if fixtures.is_empty() {
        return Ok(Vec::new());
    }
    fs::create_dir_all(out_root)?;
    let canon_out = fs::canonicalize(out_root)?;

    let mut resolved = Vec::with_capacity(fixtures.len());
    for raw in fixtures {
        let candidate = Path::new(raw);
        let found = if candidate.is_file() {
            Some(candidate.to_path_buf())
        } else if let Some(base) = spec_base.filter(|b| b.join(candidate).is_file()) {
            Some(base.join(candidate))
        } else if out_root.join(candidate).is_file() {
            Some(out_root.join(candidate))
        } else {
            None
        };

        let Some(existing_path) = found else {
            return Err(CodegenError::Validation(vec![format!(
                "sample_fixture '{raw}' does not exist on disk (real-sample oracle requires existing target samples)"
            )]));
        };

        let canon_fix = fs::canonicalize(existing_path)?;
        let stored = make_relative_path(&canon_out, &canon_fix)
            .unwrap_or_else(|| strip_win_verbatim(&canon_fix))
            .replace('\\', "/");
        resolved.push(stored);
    }
    Ok(resolved)
}

pub fn strip_win_verbatim(path: &Path) -> String {
    let raw = path.to_string_lossy();
    raw.strip_prefix(r"\\?\").unwrap_or(&raw).to_string()
}

pub fn make_relative_path(from_dir: &Path, to_file: &Path) -> Option<String> {
    let from_comps: Vec<Component<'_>> = from_dir.components().collect();
    let to_comps: Vec<Component<'_>> = to_file.components().collect();
    if from_comps.first() != to_comps.first() {
        return None;
    }
    let common = from_comps
        .iter()
        .zip(to_comps.iter())
        .take_while(|(a, b)| a == b)
        .count();
    let mut rel = PathBuf::new();
    for _ in common..from_comps.len() {
        rel.push("..");
    }
    for comp in &to_comps[common..] {
        rel.push(comp.as_os_str());
    }
    Some(rel.to_string_lossy().to_string())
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
                    offset: None,
                    endianness: None,
                    byte_len: None,
                    expected_const: Some(1),
                    description: "Format version".to_string(),
                    evidence_id: "EV-001".to_string(),
                },
                FieldSpec {
                    name: "flags".to_string(),
                    kind: FieldKind::U16,
                    offset: None,
                    endianness: None,
                    byte_len: None,
                    expected_const: None,
                    description: "Header bitmask".to_string(),
                    evidence_id: "EV-001".to_string(),
                },
                FieldSpec {
                    name: "total_bytes".to_string(),
                    kind: FieldKind::U32,
                    offset: None,
                    endianness: None,
                    byte_len: None,
                    expected_const: None,
                    description: "Declared size".to_string(),
                    evidence_id: "EV-001".to_string(),
                },
            ],
            has_chunks: true,
            magic_offset: 0,
            header_offset: None,
            expected_total_size_field: Some("total_bytes".to_string()),
            expected_chunk_count_field: None,
            flag_bits: vec![FlagBitSpec {
                name: "stereo_96k".to_string(),
                field_name: "flags".to_string(),
                bit: 1,
                description: "Marks 96kHz stereo stream".to_string(),
                evidence_id: "EV-001".to_string(),
            }],
            signature_checks: vec![],
            nested_regions: vec![],
            entry_tables: vec![],
            string_tables: vec![],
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
        sample_fixtures: vec![],
        transformation: None,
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
        assert!(gen.generated_files.contains(&"AGENTS.md".to_string()));
        let _ = fs::remove_dir_all(&temp_dir);
    }

    #[test]
    fn generates_nested_offset_tables_string_pool_schema_and_fixture_oracle() {
        use spec::{
            spec_manifest_json_schema, EntryTableSpec, NestedRegionSpec, SignatureCheckSpec,
            StringTableSpec, TransformationSpec,
        };

        // 1. Verify schema generator and helpful parse error hints
        let schema = spec_manifest_json_schema();
        assert!(schema["properties"]["format"]["properties"]["nested_regions"].is_object());
        let bad_err = SpecManifest::from_json_str(r#"{"unknown_key": 1}"#).unwrap_err();
        let err_msg = bad_err.to_string();
        assert!(err_msg.contains("Missing top-level fields"));
        assert!(err_msg.contains("Unrecognized top-level fields"));

        // 2. Build a realistic nested OS image fixture on disk with boot sector -> kernel -> strings -> files
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let work_dir = std::env::temp_dir().join(format!("artcraft-nested-{nanos}"));
        let fix_dir = work_dir.join("fixtures");
        fs::create_dir_all(&fix_dir).unwrap();
        let fixture_path = fix_dir.join("sample_os.img");

        let mut img = vec![0u8; 4096];
        img[0..3].copy_from_slice(&[0xeb, 0x3c, 0x90]);
        img[3..9].copy_from_slice(b"CLEANX");
        img[9..13].copy_from_slice(&512u32.to_le_bytes()); // kernel_offset
        img[13..17].copy_from_slice(&1024u32.to_le_bytes()); // cmd_offset
        img[17..19].copy_from_slice(&2u16.to_le_bytes()); // cmd_count
        img[19..23].copy_from_slice(&1536u32.to_le_bytes()); // strtab_offset
        img[23..27].copy_from_slice(&64u32.to_le_bytes()); // strtab_size
        img[510..512].copy_from_slice(&[0x55, 0xaa]); // MBR signature
        img[512..516].copy_from_slice(b"KRNL"); // Kernel magic
        img[516..520].copy_from_slice(&0x1000u32.to_le_bytes()); // entry_point
        // Command table @ 1024 (16-byte stride)
        img[1024..1028].copy_from_slice(b"ls\0\0");
        img[1036..1040].copy_from_slice(&1u32.to_le_bytes());
        img[1040..1044].copy_from_slice(b"cat\0");
        img[1052..1056].copy_from_slice(&2u32.to_le_bytes());
        // String table @ 1536
        img[1536..1551].copy_from_slice(b"init\0readme\0\0\0\0");
        fs::write(&fixture_path, &img).unwrap();

        let ledger = sample_ledger(ConfidenceLevel::High);
        let nested_spec = SpecManifest {
            spec_version: SPEC_SCHEMA_VERSION.to_string(),
            crate_name: "cleanx-os-tools".to_string(),
            crate_kind: CrateKind::LibraryAndCli,
            description: "Clean-room CleanX nested disk image parser".to_string(),
            evidence_ledger_sha256: None,
            required_evidence_ids: vec!["EV-001".to_string()],
            clean_room: CleanRoomAttestation {
                clean_room_only: true,
                no_proprietary_source: true,
                no_drm_bypass: true,
                zero_telemetry: true,
            },
            use_rayon: false,
            blend_sources: vec![],
            format: Some(FormatSpec {
                format_name: "CleanX-OS".to_string(),
                magic_ascii: Some("CLEANX".to_string()),
                magic_hex: None,
                magic_offset: 3,
                header_offset: Some(9),
                endianness: Endianness::Little,
                header_fields: vec![
                    FieldSpec {
                        name: "boot_jmp".to_string(),
                        kind: FieldKind::Bytes,
                        offset: Some(0),
                        endianness: None,
                        byte_len: Some(3),
                        expected_const: None,
                        description: "x86 bootstrap jump".to_string(),
                        evidence_id: "EV-001".to_string(),
                    },
                    FieldSpec {
                        name: "kernel_offset".to_string(),
                        kind: FieldKind::U32,
                        offset: None,
                        endianness: None,
                        byte_len: None,
                        expected_const: None,
                        description: "Offset of kernel region".to_string(),
                        evidence_id: "EV-001".to_string(),
                    },
                    FieldSpec {
                        name: "cmd_offset".to_string(),
                        kind: FieldKind::U32,
                        offset: None,
                        endianness: None,
                        byte_len: None,
                        expected_const: None,
                        description: "Offset of command table".to_string(),
                        evidence_id: "EV-001".to_string(),
                    },
                    FieldSpec {
                        name: "cmd_count".to_string(),
                        kind: FieldKind::U16,
                        offset: None,
                        endianness: None,
                        byte_len: None,
                        expected_const: None,
                        description: "Command entry count".to_string(),
                        evidence_id: "EV-001".to_string(),
                    },
                    FieldSpec {
                        name: "strtab_offset".to_string(),
                        kind: FieldKind::U32,
                        offset: None,
                        endianness: None,
                        byte_len: None,
                        expected_const: None,
                        description: "Offset of string table".to_string(),
                        evidence_id: "EV-001".to_string(),
                    },
                    FieldSpec {
                        name: "strtab_size".to_string(),
                        kind: FieldKind::U32,
                        offset: None,
                        endianness: None,
                        byte_len: None,
                        expected_const: None,
                        description: "Size of string table".to_string(),
                        evidence_id: "EV-001".to_string(),
                    },
                ],
                has_chunks: false,
                expected_total_size_field: None,
                expected_chunk_count_field: None,
                flag_bits: vec![],
                signature_checks: vec![SignatureCheckSpec {
                    name: "mbr_sig".to_string(),
                    offset: 510,
                    magic_ascii: None,
                    magic_hex: Some("55aa".to_string()),
                    evidence_id: "EV-001".to_string(),
                }],
                nested_regions: vec![NestedRegionSpec {
                    name: "kernel".to_string(),
                    offset: None,
                    offset_field: Some("kernel_offset".to_string()),
                    size: Some(64),
                    size_field: None,
                    magic_ascii: Some("KRNL".to_string()),
                    magic_hex: None,
                    fields: vec![FieldSpec {
                        name: "entry_point".to_string(),
                        kind: FieldKind::U32,
                        offset: None,
                        endianness: None,
                        byte_len: None,
                        expected_const: None,
                        description: "Kernel entry point".to_string(),
                        evidence_id: "EV-001".to_string(),
                    }],
                    description: "Kernel sector header".to_string(),
                    evidence_id: "EV-001".to_string(),
                }],
                entry_tables: vec![EntryTableSpec {
                    name: "commands".to_string(),
                    offset: None,
                    offset_field: Some("cmd_offset".to_string()),
                    entry_count: None,
                    count_field: Some("cmd_count".to_string()),
                    entry_size: Some(16),
                    terminator_byte: Some(0),
                    string_table_ref: Some("strings".to_string()),
                    fields: vec![
                        FieldSpec {
                            name: "name".to_string(),
                            kind: FieldKind::NullString,
                            offset: Some(0),
                            endianness: None,
                            byte_len: None,
                            expected_const: None,
                            description: "Command ASCII name".to_string(),
                            evidence_id: "EV-001".to_string(),
                        },
                        FieldSpec {
                            name: "opcode".to_string(),
                            kind: FieldKind::U32,
                            offset: Some(12),
                            endianness: None,
                            byte_len: None,
                            expected_const: None,
                            description: "Command opcode".to_string(),
                            evidence_id: "EV-001".to_string(),
                        },
                    ],
                    description: "Shell command table".to_string(),
                    evidence_id: "EV-001".to_string(),
                }],
                string_tables: vec![StringTableSpec {
                    name: "strings".to_string(),
                    offset: None,
                    offset_field: Some("strtab_offset".to_string()),
                    size: None,
                    size_field: Some("strtab_size".to_string()),
                    max_entries: None,
                    description: "Filesystem string pool".to_string(),
                    evidence_id: "EV-001".to_string(),
                }],
            }),
            state_machine: None,
            capabilities: vec![CapabilitySpec {
                id: "CAP-001".to_string(),
                name: "parse_cleanx".to_string(),
                description: "Parses boot sector, kernel region, commands, and strings".to_string(),
                source_target: None,
                evidence_ids: vec!["EV-001".to_string()],
                inputs: vec!["&[u8]".to_string()],
                outputs: vec!["Document".to_string()],
                unknowns: vec![],
            }],
            custom_features: vec![],
            preview: None,
            sample_fixtures: vec!["fixtures/sample_os.img".to_string()],
            transformation: Some(TransformationSpec {
                original_target_name: "LegacyOS".to_string(),
                clean_room_product_name: "CleanX".to_string(),
                excluded_target_brands: vec!["LegacyOS".to_string()],
                forbidden_target_strings: vec![],
                forbidden_asset_sha256: vec![],
                allowed_interop_constants: vec!["55aa".to_string()],
                maturity_label: Some("alpha (0.1.0)".to_string()),
                workflow_coverage_pct: Some(75),
            }),
            unknowns: vec!["Sector checksum unverified".to_string()],
        };

        let out_crate = work_dir.join("cleanx-crate");
        let rep = generate_crate_with_base(
            &nested_spec,
            Some(&ledger),
            &out_crate,
            true,
            Some(&work_dir),
        )
        .unwrap();
        assert!(rep.generated_files.contains(&"AGENTS.md".to_string()));
        let format_rs = fs::read_to_string(out_crate.join("src/format.rs")).unwrap();
        assert!(format_rs.contains("pub struct RegionKernel"));
        assert!(format_rs.contains("pub struct EntryCommands"));
        assert!(format_rs.contains("pub strings: StringPool"));
        let cap_rs = fs::read_to_string(out_crate.join("src/capabilities.rs")).unwrap();
        assert!(cap_rs.contains("pub fn execute_capability"));
        assert!(!cap_rs.contains("_descriptor("));
        let int_tests = fs::read_to_string(out_crate.join("tests/integration_tests.rs")).unwrap();
        assert!(int_tests.contains("integration_oracle_parses_all_real_sample_fixtures"));
        assert!(int_tests.contains("sample_os.img"));
        let readme = fs::read_to_string(out_crate.join("README.md")).unwrap();
        assert!(readme.contains("not affiliated with LegacyOS"));

        let _ = fs::remove_dir_all(&work_dir);
    }
}

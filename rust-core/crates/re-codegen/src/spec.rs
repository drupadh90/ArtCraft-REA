//! Clean-room `SpecManifest` schema and cross-ledger anti-hallucination validation.

use re_evidence::{is_valid_evidence_id, is_valid_sha256_hex, EvidenceLedger};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::HashSet;
use std::fs;
use std::path::Path;
use thiserror::Error;

pub const SPEC_SCHEMA_VERSION: &str = "1.0";

const RUST_KEYWORDS: &[&str] = &[
    "as", "break", "const", "continue", "crate", "else", "enum", "extern", "false", "fn", "for",
    "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return",
    "self", "Self", "static", "struct", "super", "trait", "true", "type", "unsafe", "use",
    "where", "while", "async", "await", "dyn", "abstract", "become", "box", "do", "final",
    "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try",
];

#[derive(Debug, Error)]
pub enum CodegenError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON parse error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("SpecManifest parse error:\n{0}")]
    SchemaHint(String),

    #[error("Evidence ledger error: {0}")]
    Evidence(#[from] re_evidence::EvidenceError),

    #[error("Specification validation failed:\n - {}", .0.join("\n - "))]
    Validation(Vec<String>),

    #[error("Target directory already contains Cargo.toml at '{0}' (pass --force to overwrite)")]
    TargetExists(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CrateKind {
    Library,
    Cli,
    LibraryAndCli,
    WebApp,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Endianness {
    Little,
    Big,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldKind {
    U8,
    U16,
    U32,
    U64,
    FourCc,
    Bytes,
    NullString,
    LenStringU8,
    LenStringU16,
    LenStringU32,
}

impl FieldKind {
    pub fn is_integer(self) -> bool {
        matches!(self, Self::U8 | Self::U16 | Self::U32 | Self::U64)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanRoomAttestation {
    pub clean_room_only: bool,
    pub no_proprietary_source: bool,
    pub no_drm_bypass: bool,
    pub zero_telemetry: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FieldSpec {
    pub name: String,
    pub kind: FieldKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub endianness: Option<Endianness>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub byte_len: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_const: Option<u64>,
    pub description: String,
    pub evidence_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlagBitSpec {
    pub name: String,
    pub field_name: String,
    pub bit: u8,
    pub description: String,
    pub evidence_id: String,
}

/// Fixed-offset magic/signature check (e.g., MBR 0x55AA at offset 510 or OS header magic at offset 3).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SignatureCheckSpec {
    pub name: String,
    pub offset: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magic_ascii: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magic_hex: Option<String>,
    pub evidence_id: String,
}

/// Offset-addressed nested structure (e.g., kernel header at offset 512 or filesystem superblock at 2048).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NestedRegionSpec {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magic_ascii: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magic_hex: Option<String>,
    #[serde(default)]
    pub fields: Vec<FieldSpec>,
    pub description: String,
    pub evidence_id: String,
}

/// Array/table of fixed-stride or structured records (e.g., command table or directory table).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryTableSpec {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_count: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub count_field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub entry_size: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub terminator_byte: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub string_table_ref: Option<String>,
    #[serde(default)]
    pub fields: Vec<FieldSpec>,
    pub description: String,
    pub evidence_id: String,
}

/// Null-terminated or length-delimited string pool (e.g., command names or filesystem strings).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StringTableSpec {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset_field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size: Option<usize>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_entries: Option<usize>,
    pub description: String,
    pub evidence_id: String,
}

/// Clean-room original-expression transformation & similarity gate configuration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransformationSpec {
    pub original_target_name: String,
    pub clean_room_product_name: String,
    #[serde(default)]
    pub excluded_target_brands: Vec<String>,
    #[serde(default)]
    pub forbidden_target_strings: Vec<String>,
    #[serde(default)]
    pub forbidden_asset_sha256: Vec<String>,
    #[serde(default)]
    pub allowed_interop_constants: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub maturity_label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub workflow_coverage_pct: Option<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormatSpec {
    pub format_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magic_ascii: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magic_hex: Option<String>,
    #[serde(default)]
    pub magic_offset: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub header_offset: Option<usize>,
    pub endianness: Endianness,
    #[serde(default)]
    pub header_fields: Vec<FieldSpec>,
    #[serde(default)]
    pub has_chunks: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_total_size_field: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expected_chunk_count_field: Option<String>,
    #[serde(default)]
    pub flag_bits: Vec<FlagBitSpec>,
    #[serde(default)]
    pub signature_checks: Vec<SignatureCheckSpec>,
    #[serde(default)]
    pub nested_regions: Vec<NestedRegionSpec>,
    #[serde(default)]
    pub entry_tables: Vec<EntryTableSpec>,
    #[serde(default)]
    pub string_tables: Vec<StringTableSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransitionSpec {
    pub from_state: String,
    pub event: String,
    pub to_state: String,
    pub evidence_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StateMachineSpec {
    pub initial_state: String,
    pub states: Vec<String>,
    pub transitions: Vec<TransitionSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilitySpec {
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_target: Option<String>,
    pub evidence_ids: Vec<String>,
    #[serde(default)]
    pub inputs: Vec<String>,
    #[serde(default)]
    pub outputs: Vec<String>,
    #[serde(default, alias = "unresolved_unknowns")]
    pub unknowns: Vec<String>,
}

fn default_true() -> bool {
    true
}

fn default_loopback_host() -> String {
    "127.0.0.1".to_string()
}

fn default_preview_port() -> u16 {
    8787
}

/// Provenance and selected-feature filter for a clean-room target included in a blend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlendSourceSpec {
    pub source_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spec_path: Option<String>,
    #[serde(default)]
    pub selected_capabilities: Vec<String>,
    #[serde(default = "default_true")]
    pub include_format: bool,
    #[serde(default = "default_true")]
    pub include_state_machine: bool,
}

/// Custom feature specification added on top of a primary or blended target.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CustomFeatureSpec {
    pub id: String,
    pub name: String,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route_path: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_label: Option<String>,
    #[serde(default)]
    pub handler_summary: String,
    #[serde(default)]
    pub inputs: Vec<String>,
    #[serde(default)]
    pub outputs: Vec<String>,
    #[serde(default)]
    pub acceptance_checks: Vec<String>,
}

/// Mandatory `localhost` preview configuration for interactive or web Rust apps.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalhostPreviewSpec {
    #[serde(default = "default_loopback_host")]
    pub host: String,
    #[serde(default = "default_preview_port")]
    pub port: u16,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ui_theme: Option<String>,
    #[serde(default)]
    pub expected_ui_markers: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecManifest {
    pub spec_version: String,
    pub crate_name: String,
    pub crate_kind: CrateKind,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_ledger_sha256: Option<String>,
    #[serde(default)]
    pub required_evidence_ids: Vec<String>,
    pub clean_room: CleanRoomAttestation,
    #[serde(default)]
    pub use_rayon: bool,
    #[serde(default)]
    pub blend_sources: Vec<BlendSourceSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<FormatSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state_machine: Option<StateMachineSpec>,
    #[serde(default)]
    pub capabilities: Vec<CapabilitySpec>,
    #[serde(default)]
    pub custom_features: Vec<CustomFeatureSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub preview: Option<LocalhostPreviewSpec>,
    #[serde(default)]
    pub sample_fixtures: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transformation: Option<TransformationSpec>,
    #[serde(default, alias = "unresolved_unknowns")]
    pub unknowns: Vec<String>,
}

/// Backward-compatible alias for `SpecManifest`.
pub type CleanRoomSpec = SpecManifest;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecValidationReport {
    pub valid: bool,
    pub crate_name: String,
    pub rust_ident: String,
    pub cited_evidence_count: usize,
    pub errors: Vec<String>,
}

impl SpecManifest {
    /// Loads a specification manifest from disk with actionable schema hints on parse failure.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, CodegenError> {
        let raw = fs::read_to_string(path)?;
        Self::from_json_str(&raw)
    }

    /// Parses a `SpecManifest` JSON string and enriches serde errors with expected schema fields.
    pub fn from_json_str(raw: &str) -> Result<Self, CodegenError> {
        let value: serde_json::Value = serde_json::from_str(raw)?;
        match serde_json::from_value::<Self>(value.clone()) {
            Ok(spec) => Ok(spec),
            Err(err) => {
                let mut hints = Vec::new();
                if let Some(obj) = value.as_object() {
                    let required = [
                        ("spec_version", "\"1.0\""),
                        ("crate_name", "\"lowercase-hyphen-name\""),
                        ("crate_kind", "\"library\" | \"cli\" | \"library_and_cli\" | \"web_app\""),
                        ("description", "\"Clean-room description\""),
                        ("clean_room", "{ clean_room_only: true, no_proprietary_source: true, no_drm_bypass: true, zero_telemetry: true }"),
                    ];
                    let missing: Vec<String> = required
                        .iter()
                        .filter(|(k, _)| !obj.contains_key(*k))
                        .map(|(k, ex)| format!("{k} (example: {ex})"))
                        .collect();
                    if !missing.is_empty() {
                        hints.push(format!("Missing top-level fields: {}", missing.join(", ")));
                    }
                    let known_top = [
                        "spec_version",
                        "crate_name",
                        "crate_kind",
                        "description",
                        "evidence_ledger_sha256",
                        "required_evidence_ids",
                        "clean_room",
                        "use_rayon",
                        "blend_sources",
                        "format",
                        "state_machine",
                        "capabilities",
                        "custom_features",
                        "preview",
                        "sample_fixtures",
                        "transformation",
                        "unknowns",
                        "unresolved_unknowns",
                    ];
                    let unknown_top: Vec<&str> = obj
                        .keys()
                        .map(String::as_str)
                        .filter(|k| !known_top.contains(k))
                        .collect();
                    if !unknown_top.is_empty() {
                        hints.push(format!(
                            "Unrecognized top-level fields: {} (expected any of: {})",
                            unknown_top.join(", "),
                            known_top.join(", ")
                        ));
                    }
                }
                hints.push("Run `re-codegen schema` for full JSON Schema or inspect SKILL.md SpecManifest reference.".to_string());
                Err(CodegenError::SchemaHint(format!(
                    "JSON decode failure: {err}\nHints:\n - {}",
                    hints.join("\n - ")
                )))
            }
        }
    }

    /// Converts Cargo package name (`my-crate`) into a valid Rust library identifier (`my_crate`).
    pub fn rust_ident(&self) -> String {
        self.crate_name.replace('-', "_")
    }

    /// Returns true when the crate exposes an interactive `localhost` preview server.
    pub fn has_localhost_preview(&self) -> bool {
        self.preview.is_some() || self.crate_kind == CrateKind::WebApp
    }

    /// Returns effective `LocalhostPreviewSpec` when preview is enabled.
    pub fn effective_preview(&self) -> Option<LocalhostPreviewSpec> {
        if let Some(p) = &self.preview {
            Some(p.clone())
        } else if self.crate_kind == CrateKind::WebApp {
            Some(LocalhostPreviewSpec {
                host: default_loopback_host(),
                port: default_preview_port(),
                title: self.crate_name.clone(),
                ui_theme: Some("clean-room-dark".to_string()),
                expected_ui_markers: vec![self.crate_name.clone()],
            })
        } else {
            None
        }
    }

    /// Resolves magic bytes from `magic_ascii` or `magic_hex` when a format is specified.
    pub fn resolve_magic_bytes(&self) -> Result<Option<Vec<u8>>, String> {
        let Some(fmt) = &self.format else {
            return Ok(None);
        };
        match (&fmt.magic_ascii, &fmt.magic_hex) {
            (Some(ascii), None) => {
                if ascii.is_empty() {
                    return Err("format.magic_ascii must not be empty".to_string());
                }
                Ok(Some(ascii.as_bytes().to_vec()))
            }
            (None, Some(hex)) => decode_hex(hex).map(Some),
            (Some(ascii), Some(hex)) => {
                let decoded = decode_hex(hex)?;
                if ascii.as_bytes() != decoded.as_slice() {
                    return Err(
                        "format.magic_ascii and format.magic_hex do not match".to_string()
                    );
                }
                Ok(Some(decoded))
            }
            (None, None) => Ok(None),
        }
    }

    /// Validates specification integrity, anti-stub requirements, and evidence confidence gates.
    pub fn validate(&self, ledger: Option<&EvidenceLedger>) -> SpecValidationReport {
        let mut errors = Vec::new();

        if self.spec_version != SPEC_SCHEMA_VERSION {
            errors.push(format!(
                "Unsupported spec_version '{}'; expected '{}'",
                self.spec_version, SPEC_SCHEMA_VERSION
            ));
        }
        if !is_valid_crate_name(&self.crate_name) {
            errors.push(format!(
                "Invalid crate_name '{}': use lowercase ASCII letters, digits, '-' or '_', starting with a letter",
                self.crate_name
            ));
        }
        let rust_ident = self.rust_ident();
        if RUST_KEYWORDS.contains(&rust_ident.as_str()) {
            errors.push(format!(
                "crate_name '{}' collides with a Rust keyword",
                self.crate_name
            ));
        }
        if self.description.trim().is_empty() {
            errors.push("description must not be empty".to_string());
        }

        if !self.clean_room.clean_room_only {
            errors.push("clean_room.clean_room_only must be true".to_string());
        }
        if !self.clean_room.no_proprietary_source {
            errors.push("clean_room.no_proprietary_source must be true".to_string());
        }
        if !self.clean_room.no_drm_bypass {
            errors.push("clean_room.no_drm_bypass must be true".to_string());
        }
        if !self.clean_room.zero_telemetry {
            errors.push("clean_room.zero_telemetry must be true".to_string());
        }

        if self.format.is_none()
            && self.state_machine.is_none()
            && self.capabilities.is_empty()
            && self.custom_features.is_empty()
        {
            errors.push(
                "SpecManifest must define at least one of: format, state_machine, capabilities, or custom_features"
                    .to_string(),
            );
        }

        let mut cited_evidence = HashSet::new();
        let mut verified_required_evidence = HashSet::new();

        if self.required_evidence_ids.is_empty() && self.custom_features.is_empty() {
            errors.push("required_evidence_ids must cite at least one EV-* ID".to_string());
        }
        for ev in &self.required_evidence_ids {
            if !is_valid_evidence_id(ev) {
                errors.push(format!("Invalid evidence_id '{ev}' in required_evidence_ids"));
            } else {
                cited_evidence.insert(ev.clone());
                verified_required_evidence.insert(ev.clone());
            }
        }

        if let Some(fmt) = &self.format {
            if fmt.format_name.trim().is_empty() {
                errors.push("format.format_name must not be empty".to_string());
            }
            if let Err(err) = self.resolve_magic_bytes() {
                errors.push(err);
            }
            let mut field_names = HashSet::new();
            let mut integer_fields = HashSet::new();
            for field in &fmt.header_fields {
                if !is_valid_rust_ident(&field.name) {
                    errors.push(format!("Invalid header field identifier '{}'", field.name));
                }
                if !field_names.insert(field.name.clone()) {
                    errors.push(format!("Duplicate header field '{}'", field.name));
                }
                if field.kind.is_integer() {
                    integer_fields.insert(field.name.clone());
                }
                if field.kind == FieldKind::Bytes && field.byte_len.unwrap_or(0) == 0 {
                    errors.push(format!(
                        "Header field '{}' of kind 'bytes' requires byte_len > 0",
                        field.name
                    ));
                }
                if !is_valid_evidence_id(&field.evidence_id) {
                    errors.push(format!(
                        "Header field '{}' cites invalid evidence_id '{}'",
                        field.name, field.evidence_id
                    ));
                } else {
                    cited_evidence.insert(field.evidence_id.clone());
                    verified_required_evidence.insert(field.evidence_id.clone());
                }
            }

            if let Some(size_field) = &fmt.expected_total_size_field {
                if !integer_fields.contains(size_field) {
                    errors.push(format!(
                        "expected_total_size_field '{}' must reference an integer header field",
                        size_field
                    ));
                }
            }
            if let Some(count_field) = &fmt.expected_chunk_count_field {
                if !fmt.has_chunks {
                    errors.push(
                        "expected_chunk_count_field requires format.has_chunks = true".to_string(),
                    );
                }
                if !integer_fields.contains(count_field) {
                    errors.push(format!(
                        "expected_chunk_count_field '{}' must reference an integer header field",
                        count_field
                    ));
                }
            }

            let mut flag_names = HashSet::new();
            for flag in &fmt.flag_bits {
                if !is_valid_rust_ident(&flag.name) {
                    errors.push(format!("Invalid flag_bit identifier '{}'", flag.name));
                }
                if !flag_names.insert(flag.name.clone()) {
                    errors.push(format!("Duplicate flag_bit '{}'", flag.name));
                }
                if !integer_fields.contains(&flag.field_name) {
                    errors.push(format!(
                        "flag_bit '{}' references unknown or non-integer field '{}'",
                        flag.name, flag.field_name
                    ));
                }
                if flag.bit >= 64 {
                    errors.push(format!("flag_bit '{}' bit index must be < 64", flag.name));
                }
                if !is_valid_evidence_id(&flag.evidence_id) {
                    errors.push(format!(
                        "flag_bit '{}' cites invalid evidence_id '{}'",
                        flag.name, flag.evidence_id
                    ));
                } else {
                    cited_evidence.insert(flag.evidence_id.clone());
                    verified_required_evidence.insert(flag.evidence_id.clone());
                }
            }

            for sig in &fmt.signature_checks {
                if sig.name.trim().is_empty() {
                    errors.push("signature_check.name must not be empty".to_string());
                }
                if let Err(msg) = resolve_pair_magic(
                    &format!("signature_check '{}'", sig.name),
                    &sig.magic_ascii,
                    &sig.magic_hex,
                ) {
                    errors.push(msg);
                } else if sig.magic_ascii.is_none() && sig.magic_hex.is_none() {
                    errors.push(format!(
                        "signature_check '{}' requires magic_ascii or magic_hex",
                        sig.name
                    ));
                }
                if !is_valid_evidence_id(&sig.evidence_id) {
                    errors.push(format!(
                        "signature_check '{}' cites invalid evidence_id '{}'",
                        sig.name, sig.evidence_id
                    ));
                } else {
                    cited_evidence.insert(sig.evidence_id.clone());
                    verified_required_evidence.insert(sig.evidence_id.clone());
                }
            }

            let mut string_table_names = HashSet::new();
            for st in &fmt.string_tables {
                if !is_valid_rust_ident(&st.name) {
                    errors.push(format!("Invalid string_table identifier '{}'", st.name));
                }
                if !string_table_names.insert(st.name.clone()) {
                    errors.push(format!("Duplicate string_table '{}'", st.name));
                }
                if st.offset.is_none() && st.offset_field.is_none() {
                    errors.push(format!(
                        "string_table '{}' must declare offset or offset_field",
                        st.name
                    ));
                }
                if let Some(off_f) = &st.offset_field {
                    if !integer_fields.contains(off_f) {
                        errors.push(format!(
                            "string_table '{}' offset_field '{}' must reference an integer header field",
                            st.name, off_f
                        ));
                    }
                }
                if let Some(sz_f) = &st.size_field {
                    if !integer_fields.contains(sz_f) {
                        errors.push(format!(
                            "string_table '{}' size_field '{}' must reference an integer header field",
                            st.name, sz_f
                        ));
                    }
                }
                if !is_valid_evidence_id(&st.evidence_id) {
                    errors.push(format!(
                        "string_table '{}' cites invalid evidence_id '{}'",
                        st.name, st.evidence_id
                    ));
                } else {
                    cited_evidence.insert(st.evidence_id.clone());
                    verified_required_evidence.insert(st.evidence_id.clone());
                }
            }

            let mut region_names = HashSet::new();
            for region in &fmt.nested_regions {
                if !is_valid_rust_ident(&region.name) {
                    errors.push(format!("Invalid nested_region identifier '{}'", region.name));
                }
                if !region_names.insert(region.name.clone()) {
                    errors.push(format!("Duplicate nested_region '{}'", region.name));
                }
                if region.offset.is_none() && region.offset_field.is_none() {
                    errors.push(format!(
                        "nested_region '{}' must declare offset or offset_field",
                        region.name
                    ));
                }
                if let Some(off_f) = &region.offset_field {
                    if !integer_fields.contains(off_f) {
                        errors.push(format!(
                            "nested_region '{}' offset_field '{}' must reference an integer header field",
                            region.name, off_f
                        ));
                    }
                }
                if let Some(sz_f) = &region.size_field {
                    if !integer_fields.contains(sz_f) {
                        errors.push(format!(
                            "nested_region '{}' size_field '{}' must reference an integer header field",
                            region.name, sz_f
                        ));
                    }
                }
                if let Err(msg) = resolve_pair_magic(
                    &format!("nested_region '{}'", region.name),
                    &region.magic_ascii,
                    &region.magic_hex,
                ) {
                    errors.push(msg);
                }
                if !is_valid_evidence_id(&region.evidence_id) {
                    errors.push(format!(
                        "nested_region '{}' cites invalid evidence_id '{}'",
                        region.name, region.evidence_id
                    ));
                } else {
                    cited_evidence.insert(region.evidence_id.clone());
                    verified_required_evidence.insert(region.evidence_id.clone());
                }
                let mut rfields = HashSet::new();
                for rf in &region.fields {
                    if !is_valid_rust_ident(&rf.name) {
                        errors.push(format!(
                            "nested_region '{}' has invalid field identifier '{}'",
                            region.name, rf.name
                        ));
                    }
                    if !rfields.insert(rf.name.clone()) {
                        errors.push(format!(
                            "nested_region '{}' has duplicate field '{}'",
                            region.name, rf.name
                        ));
                    }
                    if rf.kind == FieldKind::Bytes && rf.byte_len.unwrap_or(0) == 0 {
                        errors.push(format!(
                            "nested_region '{}' bytes field '{}' requires byte_len > 0",
                            region.name, rf.name
                        ));
                    }
                    if !is_valid_evidence_id(&rf.evidence_id) {
                        errors.push(format!(
                            "nested_region '{}' field '{}' cites invalid evidence_id '{}'",
                            region.name, rf.name, rf.evidence_id
                        ));
                    } else {
                        cited_evidence.insert(rf.evidence_id.clone());
                        verified_required_evidence.insert(rf.evidence_id.clone());
                    }
                }
            }

            let mut table_names = HashSet::new();
            for table in &fmt.entry_tables {
                if !is_valid_rust_ident(&table.name) {
                    errors.push(format!("Invalid entry_table identifier '{}'", table.name));
                }
                if !table_names.insert(table.name.clone()) {
                    errors.push(format!("Duplicate entry_table '{}'", table.name));
                }
                if table.offset.is_none() && table.offset_field.is_none() {
                    errors.push(format!(
                        "entry_table '{}' must declare offset or offset_field",
                        table.name
                    ));
                }
                if table.entry_count.is_none() && table.count_field.is_none() {
                    errors.push(format!(
                        "entry_table '{}' must declare entry_count or count_field",
                        table.name
                    ));
                }
                if let Some(off_f) = &table.offset_field {
                    if !integer_fields.contains(off_f) {
                        errors.push(format!(
                            "entry_table '{}' offset_field '{}' must reference an integer header field",
                            table.name, off_f
                        ));
                    }
                }
                if let Some(cnt_f) = &table.count_field {
                    if !integer_fields.contains(cnt_f) {
                        errors.push(format!(
                            "entry_table '{}' count_field '{}' must reference an integer header field",
                            table.name, cnt_f
                        ));
                    }
                }
                if let Some(st_ref) = &table.string_table_ref {
                    if !string_table_names.contains(st_ref) {
                        errors.push(format!(
                            "entry_table '{}' string_table_ref '{}' does not match any string_table",
                            table.name, st_ref
                        ));
                    }
                }
                if table.fields.is_empty() {
                    errors.push(format!("entry_table '{}' must declare >= 1 field", table.name));
                }
                if !is_valid_evidence_id(&table.evidence_id) {
                    errors.push(format!(
                        "entry_table '{}' cites invalid evidence_id '{}'",
                        table.name, table.evidence_id
                    ));
                } else {
                    cited_evidence.insert(table.evidence_id.clone());
                    verified_required_evidence.insert(table.evidence_id.clone());
                }
                let mut tfields = HashSet::new();
                for tf in &table.fields {
                    if !is_valid_rust_ident(&tf.name) {
                        errors.push(format!(
                            "entry_table '{}' has invalid field identifier '{}'",
                            table.name, tf.name
                        ));
                    }
                    if !tfields.insert(tf.name.clone()) {
                        errors.push(format!(
                            "entry_table '{}' has duplicate field '{}'",
                            table.name, tf.name
                        ));
                    }
                    if tf.kind == FieldKind::Bytes && tf.byte_len.unwrap_or(0) == 0 {
                        errors.push(format!(
                            "entry_table '{}' bytes field '{}' requires byte_len > 0",
                            table.name, tf.name
                        ));
                    }
                    if !is_valid_evidence_id(&tf.evidence_id) {
                        errors.push(format!(
                            "entry_table '{}' field '{}' cites invalid evidence_id '{}'",
                            table.name, tf.name, tf.evidence_id
                        ));
                    } else {
                        cited_evidence.insert(tf.evidence_id.clone());
                        verified_required_evidence.insert(tf.evidence_id.clone());
                    }
                }
            }
        }

        if let Some(sm) = &self.state_machine {
            if sm.states.is_empty() {
                errors.push("state_machine.states must not be empty".to_string());
            }
            let state_set: HashSet<&str> = sm.states.iter().map(String::as_str).collect();
            for s in &sm.states {
                if !is_valid_pascal_ident(s) {
                    errors.push(format!(
                        "state_machine state '{}' must be a valid PascalCase Rust identifier",
                        s
                    ));
                }
            }
            if !state_set.contains(sm.initial_state.as_str()) {
                errors.push(format!(
                    "state_machine.initial_state '{}' is not listed in state_machine.states",
                    sm.initial_state
                ));
            }
            for tr in &sm.transitions {
                if !state_set.contains(tr.from_state.as_str()) {
                    errors.push(format!(
                        "Transition from_state '{}' is not in state_machine.states",
                        tr.from_state
                    ));
                }
                if !state_set.contains(tr.to_state.as_str()) {
                    errors.push(format!(
                        "Transition to_state '{}' is not in state_machine.states",
                        tr.to_state
                    ));
                }
                if !is_valid_pascal_ident(&tr.event) {
                    errors.push(format!(
                        "Transition event '{}' must be a valid PascalCase Rust identifier",
                        tr.event
                    ));
                }
                if !is_valid_evidence_id(&tr.evidence_id) {
                    errors.push(format!(
                        "Transition '{}' cites invalid evidence_id '{}'",
                        tr.event, tr.evidence_id
                    ));
                } else {
                    cited_evidence.insert(tr.evidence_id.clone());
                    verified_required_evidence.insert(tr.evidence_id.clone());
                }
            }
        }

        let mut cap_ids = HashSet::new();
        for cap in &self.capabilities {
            if cap.id.trim().is_empty() {
                errors.push("Capability id must not be empty".to_string());
            }
            if !cap_ids.insert(cap.id.clone()) {
                errors.push(format!("Duplicate capability id '{}'", cap.id));
            }
            if !is_valid_rust_ident(&cap.name) {
                errors.push(format!(
                    "Capability '{}' has invalid Rust identifier name '{}'",
                    cap.id, cap.name
                ));
            }
            if cap.evidence_ids.is_empty() {
                errors.push(format!("Capability '{}' must cite >= 1 evidence_id", cap.id));
            }
            for ev in &cap.evidence_ids {
                if !is_valid_evidence_id(ev) {
                    errors.push(format!(
                        "Capability '{}' cites invalid evidence_id '{}'",
                        cap.id, ev
                    ));
                } else {
                    cited_evidence.insert(ev.clone());
                    verified_required_evidence.insert(ev.clone());
                }
            }
        }

        let mut custom_ids = HashSet::new();
        let mut custom_names = HashSet::new();
        for feat in &self.custom_features {
            if feat.id.trim().is_empty() {
                errors.push("Custom feature id must not be empty".to_string());
            }
            if !custom_ids.insert(feat.id.clone()) {
                errors.push(format!("Duplicate custom feature id '{}'", feat.id));
            }
            if !is_valid_rust_ident(&feat.name) {
                errors.push(format!(
                    "Custom feature '{}' has invalid Rust identifier name '{}'",
                    feat.id, feat.name
                ));
            }
            if !custom_names.insert(feat.name.clone()) {
                errors.push(format!("Duplicate custom feature name '{}'", feat.name));
            }
            if feat.description.trim().is_empty() {
                errors.push(format!("Custom feature '{}' has an empty description", feat.id));
            }
        }

        if let Some(preview) = &self.preview {
            let host = preview.host.trim();
            if host != "127.0.0.1" && host != "localhost" {
                errors.push(format!(
                    "preview.host '{}' must be '127.0.0.1' or 'localhost'",
                    preview.host
                ));
            }
            if preview.port < 1024 {
                errors.push(format!(
                    "preview.port {} must be an unprivileged port (>= 1024)",
                    preview.port
                ));
            }
            if preview.title.trim().is_empty() {
                errors.push("preview.title must not be empty".to_string());
            }
        }

        if let Some(trans) = &self.transformation {
            if trans.original_target_name.trim().is_empty() {
                errors.push("transformation.original_target_name must not be empty".to_string());
            }
            if trans.clean_room_product_name.trim().is_empty() {
                errors.push("transformation.clean_room_product_name must not be empty".to_string());
            }
            let crate_lower = self.crate_name.to_ascii_lowercase();
            for brand in &trans.excluded_target_brands {
                let b = brand.trim().to_ascii_lowercase();
                if !b.is_empty() && crate_lower.contains(&b) {
                    errors.push(format!(
                        "crate_name '{}' must not contain excluded target brand '{}'",
                        self.crate_name, brand
                    ));
                }
            }
            for hash in &trans.forbidden_asset_sha256 {
                if !is_valid_sha256_hex(hash) {
                    errors.push(format!(
                        "transformation.forbidden_asset_sha256 '{}' must be 64 lowercase hex chars",
                        hash
                    ));
                }
            }
            if let Some(cov) = trans.workflow_coverage_pct {
                if cov > 100 {
                    errors.push(format!(
                        "transformation.workflow_coverage_pct {} must be <= 100",
                        cov
                    ));
                }
            }
        }

        if let Some(ledger) = ledger {
            let ledger_report = ledger.validate();
            if !ledger_report.valid {
                for err in ledger_report.errors {
                    errors.push(format!("Ledger error: {err}"));
                }
            }
            for ev in &cited_evidence {
                match ledger.find_entry(ev) {
                    None => errors.push(format!(
                        "Spec cites evidence_id '{ev}' which does not exist in the evidence ledger"
                    )),
                    Some(entry) if !entry.confidence.is_verified() => {
                        if verified_required_evidence.contains(ev) {
                            errors.push(format!(
                                "Spec promotes unverified/low-confidence evidence '{ev}' (confidence='{}'); verify it to 'high'|'medium' or quarantine it in unknowns",
                                entry.confidence
                            ));
                        }
                    }
                    Some(_) => {}
                }
            }
        }

        SpecValidationReport {
            valid: errors.is_empty(),
            crate_name: self.crate_name.clone(),
            rust_ident,
            cited_evidence_count: cited_evidence.len(),
            errors,
        }
    }
}

fn is_valid_crate_name(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_lowercase()
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
}

fn is_valid_rust_ident(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    let valid_chars = (first.is_ascii_lowercase() || first == '_')
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
    valid_chars && !RUST_KEYWORDS.contains(&name)
}

fn is_valid_pascal_ident(name: &str) -> bool {
    let mut chars = name.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    first.is_ascii_uppercase()
        && chars.all(|c| c.is_ascii_alphanumeric())
        && !RUST_KEYWORDS.contains(&name)
}

pub fn decode_hex(input: &str) -> Result<Vec<u8>, String> {
    let cleaned: String = input.chars().filter(|c| !c.is_whitespace()).collect();
    if cleaned.is_empty() || cleaned.len() % 2 != 0 {
        return Err("hex string must have a non-empty even number of digits".to_string());
    }
    let mut bytes = Vec::with_capacity(cleaned.len() / 2);
    let raw = cleaned.as_bytes();
    for pair in raw.chunks_exact(2) {
        let s = std::str::from_utf8(pair).map_err(|_| "invalid UTF-8 in hex".to_string())?;
        let val = u8::from_str_radix(s, 16).map_err(|_| format!("invalid hex byte '{s}'"))?;
        bytes.push(val);
    }
    Ok(bytes)
}

fn resolve_pair_magic(
    ctx: &str,
    ascii: &Option<String>,
    hex: &Option<String>,
) -> Result<Option<Vec<u8>>, String> {
    match (ascii, hex) {
        (Some(a), None) => {
            if a.is_empty() {
                return Err(format!("{ctx}.magic_ascii must not be empty"));
            }
            Ok(Some(a.as_bytes().to_vec()))
        }
        (None, Some(h)) => decode_hex(h).map(Some),
        (Some(a), Some(h)) => {
            let decoded = decode_hex(h)?;
            if a.as_bytes() != decoded.as_slice() {
                return Err(format!("{ctx}.magic_ascii and magic_hex do not match"));
            }
            Ok(Some(decoded))
        }
        (None, None) => Ok(None),
    }
}

/// Generates a machine-readable Draft 2020-12 JSON Schema describing every `SpecManifest` field.
pub fn spec_manifest_json_schema() -> serde_json::Value {
    let field_schema = json!({
        "type": "object",
        "required": ["name", "kind", "description", "evidence_id"],
        "properties": {
            "name": { "type": "string", "description": "Valid snake_case Rust identifier" },
            "kind": { "type": "string", "enum": ["u8", "u16", "u32", "u64", "four_cc", "bytes", "null_string", "len_string_u8", "len_string_u16", "len_string_u32"] },
            "offset": { "type": "integer", "minimum": 0, "description": "Optional explicit byte offset to seek to before reading" },
            "endianness": { "type": "string", "enum": ["little", "big"] },
            "byte_len": { "type": "integer", "minimum": 1, "description": "Required when kind is 'bytes'" },
            "expected_const": { "type": "integer", "minimum": 0 },
            "description": { "type": "string" },
            "evidence_id": { "type": "string", "pattern": "^EV-[A-Za-z0-9_-]+$" }
        }
    });

    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "title": "ArtCraft-REA SpecManifest",
        "type": "object",
        "required": ["spec_version", "crate_name", "crate_kind", "description", "clean_room"],
        "properties": {
            "spec_version": { "const": SPEC_SCHEMA_VERSION },
            "crate_name": { "type": "string", "pattern": "^[a-z][a-z0-9_-]*$" },
            "crate_kind": { "type": "string", "enum": ["library", "cli", "library_and_cli", "web_app"] },
            "description": { "type": "string" },
            "evidence_ledger_sha256": { "type": ["string", "null"] },
            "required_evidence_ids": { "type": "array", "items": { "type": "string" } },
            "clean_room": {
                "type": "object",
                "required": ["clean_room_only", "no_proprietary_source", "no_drm_bypass", "zero_telemetry"],
                "properties": {
                    "clean_room_only": { "const": true },
                    "no_proprietary_source": { "const": true },
                    "no_drm_bypass": { "const": true },
                    "zero_telemetry": { "const": true }
                }
            },
            "use_rayon": { "type": "boolean" },
            "blend_sources": { "type": "array" },
            "format": {
                "type": ["object", "null"],
                "required": ["format_name", "endianness"],
                "properties": {
                    "format_name": { "type": "string" },
                    "magic_ascii": { "type": ["string", "null"] },
                    "magic_hex": { "type": ["string", "null"] },
                    "magic_offset": { "type": "integer", "minimum": 0, "default": 0 },
                    "header_offset": { "type": ["integer", "null"], "minimum": 0 },
                    "endianness": { "type": "string", "enum": ["little", "big"] },
                    "header_fields": { "type": "array", "items": field_schema },
                    "has_chunks": { "type": "boolean" },
                    "expected_total_size_field": { "type": ["string", "null"] },
                    "expected_chunk_count_field": { "type": ["string", "null"] },
                    "flag_bits": { "type": "array" },
                    "signature_checks": { "type": "array" },
                    "nested_regions": { "type": "array" },
                    "entry_tables": { "type": "array" },
                    "string_tables": { "type": "array" }
                }
            },
            "state_machine": { "type": ["object", "null"] },
            "capabilities": { "type": "array" },
            "custom_features": { "type": "array" },
            "preview": { "type": ["object", "null"] },
            "sample_fixtures": { "type": "array", "items": { "type": "string" } },
            "transformation": {
                "type": ["object", "null"],
                "required": ["original_target_name", "clean_room_product_name"],
                "properties": {
                    "original_target_name": { "type": "string" },
                    "clean_room_product_name": { "type": "string" },
                    "excluded_target_brands": { "type": "array", "items": { "type": "string" } },
                    "forbidden_target_strings": { "type": "array", "items": { "type": "string" } },
                    "forbidden_asset_sha256": { "type": "array", "items": { "type": "string" } },
                    "allowed_interop_constants": { "type": "array", "items": { "type": "string" } },
                    "maturity_label": { "type": ["string", "null"] },
                    "workflow_coverage_pct": { "type": ["integer", "null"], "minimum": 0, "maximum": 100 }
                }
            },
            "unknowns": { "type": "array", "items": { "type": "string" } }
        }
    })
}

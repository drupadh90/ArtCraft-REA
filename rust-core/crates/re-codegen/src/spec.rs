//! Clean-room `SpecManifest` schema and cross-ledger anti-hallucination validation.

use re_evidence::{is_valid_evidence_id, EvidenceLedger};
use serde::{Deserialize, Serialize};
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FormatSpec {
    pub format_name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magic_ascii: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub magic_hex: Option<String>,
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
    pub evidence_ids: Vec<String>,
    #[serde(default)]
    pub inputs: Vec<String>,
    #[serde(default)]
    pub outputs: Vec<String>,
    #[serde(default, alias = "unresolved_unknowns")]
    pub unknowns: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpecManifest {
    pub spec_version: String,
    pub crate_name: String,
    pub crate_kind: CrateKind,
    pub description: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_ledger_sha256: Option<String>,
    pub required_evidence_ids: Vec<String>,
    pub clean_room: CleanRoomAttestation,
    #[serde(default)]
    pub use_rayon: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub format: Option<FormatSpec>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub state_machine: Option<StateMachineSpec>,
    #[serde(default)]
    pub capabilities: Vec<CapabilitySpec>,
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
    /// Loads a specification manifest from disk.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, CodegenError> {
        let raw = fs::read_to_string(path)?;
        Ok(serde_json::from_str(&raw)?)
    }

    /// Converts Cargo package name (`my-crate`) into a valid Rust library identifier (`my_crate`).
    pub fn rust_ident(&self) -> String {
        self.crate_name.replace('-', "_")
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

        if self.format.is_none() && self.state_machine.is_none() && self.capabilities.is_empty() {
            errors.push(
                "SpecManifest must define at least one of: format, state_machine, or capabilities"
                    .to_string(),
            );
        }

        let mut cited_evidence = HashSet::new();
        let mut verified_required_evidence = HashSet::new();

        if self.required_evidence_ids.is_empty() {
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

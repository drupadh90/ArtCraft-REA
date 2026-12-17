//! Clean-room evidence ledger, falsifiable claim validation, ledger diffing, and deterministic snapshots.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fmt;
use std::fs;
use std::path::Path;
use std::str::FromStr;
use thiserror::Error;

/// Current supported schema version for ArtCraft-REA evidence ledgers.
pub const EVIDENCE_SCHEMA_VERSION: &str = "1.0";

/// Errors produced by evidence ledger loading, validation, diffing, and snapshot creation.
#[derive(Debug, Error)]
pub enum EvidenceError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("JSON serialization error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("Invalid enum value '{value}' for {kind}")]
    InvalidEnum { kind: &'static str, value: String },

    #[error("Duplicate evidence ID: {0}")]
    DuplicateEvidenceId(String),

    #[error("Duplicate limitation ID: {0}")]
    DuplicateLimitationId(String),

    #[error("Evidence validation failed:\n - {}", .0.join("\n - "))]
    Validation(Vec<String>),
}

/// Confidence rating assigned to an evidence entry.
///
/// Canonical values are `high`, `medium`, `low`, and `unverified`.
/// Legacy aliases (`confirmed`, `inferred`, `hypothesis`) are accepted on deserialization/parsing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfidenceLevel {
    #[serde(alias = "confirmed")]
    High,
    #[serde(alias = "inferred")]
    Medium,
    #[serde(alias = "hypothesis")]
    Low,
    Unverified,
}

impl ConfidenceLevel {
    /// Returns true when the claim is corroborated enough to drive verified code generation.
    pub fn is_verified(self) -> bool {
        matches!(self, Self::High | Self::Medium)
    }
}

impl fmt::Display for ConfidenceLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Low => "low",
            Self::Unverified => "unverified",
        };
        f.write_str(label)
    }
}

impl FromStr for ConfidenceLevel {
    type Err = EvidenceError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "high" | "confirmed" => Ok(Self::High),
            "medium" | "inferred" => Ok(Self::Medium),
            "low" | "hypothesis" => Ok(Self::Low),
            "unverified" => Ok(Self::Unverified),
            other => Err(EvidenceError::InvalidEnum {
                kind: "confidence",
                value: other.to_string(),
            }),
        }
    }
}

/// Classification of the clean-room source backing an evidence entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceType {
    PublicSpec,
    BlackBoxOutput,
    BinaryFixture,
    ProtocolCapture,
    DifferentialTest,
    CustomFeature,
}

impl fmt::Display for SourceType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::PublicSpec => "public_spec",
            Self::BlackBoxOutput => "black_box_output",
            Self::BinaryFixture => "binary_fixture",
            Self::ProtocolCapture => "protocol_capture",
            Self::DifferentialTest => "differential_test",
            Self::CustomFeature => "custom_feature",
        };
        f.write_str(label)
    }
}

impl FromStr for SourceType {
    type Err = EvidenceError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "public_spec" => Ok(Self::PublicSpec),
            "black_box_output" => Ok(Self::BlackBoxOutput),
            "binary_fixture" => Ok(Self::BinaryFixture),
            "protocol_capture" => Ok(Self::ProtocolCapture),
            "differential_test" => Ok(Self::DifferentialTest),
            "custom_feature" => Ok(Self::CustomFeature),
            other => Err(EvidenceError::InvalidEnum {
                kind: "source_type",
                value: other.to_string(),
            }),
        }
    }
}

/// Severity classification for tracked limitations or unverified edges.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImpactLevel {
    Blocking,
    Degraded,
    Cosmetic,
}

impl fmt::Display for ImpactLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Blocking => "blocking",
            Self::Degraded => "degraded",
            Self::Cosmetic => "cosmetic",
        };
        f.write_str(label)
    }
}

impl FromStr for ImpactLevel {
    type Err = EvidenceError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "blocking" => Ok(Self::Blocking),
            "degraded" => Ok(Self::Degraded),
            "cosmetic" => Ok(Self::Cosmetic),
            other => Err(EvidenceError::InvalidEnum {
                kind: "impact",
                value: other.to_string(),
            }),
        }
    }
}

/// Mandatory clean-room compliance assertions stored with every ledger.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanRoomGuard {
    pub clean_room_only: bool,
    pub prohibited_sources_excluded: bool,
    pub no_drm_bypass: bool,
    pub telemetry_disabled: bool,
}

impl CleanRoomGuard {
    /// Returns a fully enforced clean-room guard with every invariant enabled.
    pub fn enforced() -> Self {
        Self {
            clean_room_only: true,
            prohibited_sources_excluded: true,
            no_drm_bypass: true,
            telemetry_disabled: true,
        }
    }

    /// Returns true only when all four clean-room invariants are asserted.
    pub fn is_compliant(&self) -> bool {
        self.clean_room_only
            && self.prohibited_sources_excluded
            && self.no_drm_bypass
            && self.telemetry_disabled
    }
}

impl Default for CleanRoomGuard {
    fn default() -> Self {
        Self::enforced()
    }
}

/// Optional byte span within an inspected fixture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ByteRange {
    pub offset: u64,
    pub length: u64,
}

/// Individual verifiable clean-room finding with falsification check and quarantined unknowns.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceEntry {
    pub evidence_id: String,
    pub title: String,
    pub source_type: SourceType,
    pub source_ref: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_target: Option<String>,
    pub confidence: ConfidenceLevel,
    pub observations: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub falsification_check: Option<String>,
    #[serde(default, alias = "unresolved_unknowns")]
    pub unknowns: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fixture_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub byte_range: Option<ByteRange>,
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Explicitly tracked limitation, ambiguity, or unimplemented edge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LimitationEntry {
    pub limitation_id: String,
    pub description: String,
    pub impact: ImpactLevel,
    #[serde(default)]
    pub related_evidence: Vec<String>,
    pub mitigation: String,
}

/// Justified functional interoperability fact preserved across the clean-room wall.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InteropJustification {
    pub artifact_or_constant: String,
    pub reason: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence_id: Option<String>,
}

/// Logged phase transition proving observer/builder clean-room separation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProvenanceEvent {
    pub phase: String,
    pub role: String,
    pub actor_id: String,
    #[serde(default)]
    pub input_refs: Vec<String>,
    #[serde(default)]
    pub output_refs: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub recorded_at_utc: Option<String>,
    pub notes: String,
}

/// Clean-room Observer / Builder separation & transformation provenance record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanRoomProvenance {
    pub observer_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builder_id: Option<String>,
    /// Either `"separate_agents"` or `"logged_phases"`.
    pub separation_mode: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub spec_md_sha256: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub builder_received_only_spec: Option<bool>,
    #[serde(default)]
    pub handoff_notes: String,
    #[serde(default)]
    pub transformation_notes: String,
    #[serde(default)]
    pub interop_justifications: Vec<InteropJustification>,
    #[serde(default)]
    pub phase_log: Vec<ProvenanceEvent>,
}

/// Top-level clean-room evidence manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceLedger {
    pub schema_version: String,
    pub project_name: String,
    pub target_domain: String,
    pub clean_room: CleanRoomGuard,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provenance: Option<CleanRoomProvenance>,
    #[serde(default)]
    pub entries: Vec<EvidenceEntry>,
    #[serde(default)]
    pub limitations: Vec<LimitationEntry>,
    #[serde(default)]
    pub unknowns: Vec<String>,
}

/// Structured result of validating an `EvidenceLedger`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationReport {
    pub valid: bool,
    pub strict_ready: bool,
    pub entry_count: usize,
    pub high_count: usize,
    pub medium_count: usize,
    pub low_count: usize,
    pub unverified_count: usize,
    pub unknown_count: usize,
    pub blocking_limitation_count: usize,
    pub errors: Vec<String>,
    pub warnings: Vec<String>,
}

/// Deterministic, content-addressed snapshot of an `EvidenceLedger`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SnapshotRecord {
    pub schema_version: String,
    pub project_name: String,
    pub target_domain: String,
    pub ledger_sha256: String,
    pub entry_count: usize,
    pub high_confidence_count: usize,
    pub medium_confidence_count: usize,
    pub unknown_count: usize,
    pub blocking_limitations: usize,
    pub canonical_ledger: EvidenceLedger,
}

/// Confidence change recorded when diffing two versions of an `EvidenceLedger`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfidenceChange {
    pub evidence_id: String,
    pub before: ConfidenceLevel,
    pub after: ConfidenceLevel,
}

/// Structural diff comparing an earlier `EvidenceLedger` to an updated `EvidenceLedger`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerDiffReport {
    pub added_evidence: Vec<String>,
    pub removed_evidence: Vec<String>,
    pub confidence_changes: Vec<ConfidenceChange>,
    pub resolved_unknowns: Vec<String>,
    pub newly_added_unknowns: Vec<String>,
    pub added_limitations: Vec<String>,
    pub removed_limitations: Vec<String>,
}

impl EvidenceLedger {
    /// Creates a new clean-room ledger with enforced compliance flags.
    pub fn new(project_name: impl Into<String>, target_domain: impl Into<String>) -> Self {
        Self {
            schema_version: EVIDENCE_SCHEMA_VERSION.to_string(),
            project_name: project_name.into(),
            target_domain: target_domain.into(),
            clean_room: CleanRoomGuard::enforced(),
            provenance: None,
            entries: Vec::new(),
            limitations: Vec::new(),
            unknowns: Vec::new(),
        }
    }

    /// Loads an `EvidenceLedger` from a JSON file on disk.
    pub fn load(path: impl AsRef<Path>) -> Result<Self, EvidenceError> {
        let raw = fs::read_to_string(path)?;
        Ok(serde_json::from_str(&raw)?)
    }

    /// Writes the ledger as deterministic pretty JSON.
    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), EvidenceError> {
        if let Some(parent) = path.as_ref().parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent)?;
            }
        }
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, format!("{json}\n"))?;
        Ok(())
    }

    /// Appends a new evidence entry after rejecting duplicate IDs.
    pub fn add_entry(&mut self, entry: EvidenceEntry) -> Result<(), EvidenceError> {
        if self
            .entries
            .iter()
            .any(|existing| existing.evidence_id == entry.evidence_id)
        {
            return Err(EvidenceError::DuplicateEvidenceId(entry.evidence_id));
        }
        self.entries.push(entry);
        Ok(())
    }

    /// Appends a limitation entry after rejecting duplicate IDs.
    pub fn add_limitation(&mut self, limitation: LimitationEntry) -> Result<(), EvidenceError> {
        if self
            .limitations
            .iter()
            .any(|existing| existing.limitation_id == limitation.limitation_id)
        {
            return Err(EvidenceError::DuplicateLimitationId(
                limitation.limitation_id,
            ));
        }
        self.limitations.push(limitation);
        Ok(())
    }

    /// Returns a reference to an entry by `EV-*` identifier.
    pub fn find_entry(&self, id: &str) -> Option<&EvidenceEntry> {
        self.entries.iter().find(|entry| entry.evidence_id == id)
    }

    /// Checks whether a given `EV-*` identifier exists in the ledger.
    pub fn contains_evidence_id(&self, id: &str) -> bool {
        self.find_entry(id).is_some()
    }

    /// Collects all unique unknowns across top-level ledger `unknowns` and per-entry `unknowns`.
    pub fn all_unknowns(&self) -> Vec<String> {
        let mut set = BTreeSet::new();
        for u in &self.unknowns {
            if !u.trim().is_empty() {
                set.insert(u.clone());
            }
        }
        for entry in &self.entries {
            for u in &entry.unknowns {
                if !u.trim().is_empty() {
                    set.insert(u.clone());
                }
            }
        }
        set.into_iter().collect()
    }

    /// Returns a canonically sorted copy for deterministic serialization and hashing.
    pub fn canonicalize(&self) -> Self {
        let mut copy = self.clone();
        for entry in &mut copy.entries {
            entry.tags.sort();
            entry.tags.dedup();
            entry.unknowns.sort();
            entry.unknowns.dedup();
        }
        copy.entries
            .sort_by(|a, b| a.evidence_id.cmp(&b.evidence_id));

        for lim in &mut copy.limitations {
            lim.related_evidence.sort();
            lim.related_evidence.dedup();
        }
        copy.limitations
            .sort_by(|a, b| a.limitation_id.cmp(&b.limitation_id));
        copy.unknowns.sort();
        copy.unknowns.dedup();
        copy
    }

    /// Validates schema integrity, clean-room assertions, falsification checks, and cross-references.
    pub fn validate(&self) -> ValidationReport {
        let mut errors = Vec::new();
        let mut warnings = Vec::new();

        if self.schema_version != EVIDENCE_SCHEMA_VERSION {
            errors.push(format!(
                "Unsupported schema_version '{}'; expected '{}'",
                self.schema_version, EVIDENCE_SCHEMA_VERSION
            ));
        }
        if self.project_name.trim().is_empty() {
            errors.push("project_name must not be empty".to_string());
        }
        if self.target_domain.trim().is_empty() {
            errors.push("target_domain must not be empty".to_string());
        }
        if !self.clean_room.clean_room_only {
            errors.push("clean_room.clean_room_only must be true".to_string());
        }
        if !self.clean_room.prohibited_sources_excluded {
            errors.push("clean_room.prohibited_sources_excluded must be true".to_string());
        }
        if !self.clean_room.no_drm_bypass {
            errors.push("clean_room.no_drm_bypass must be true".to_string());
        }
        if !self.clean_room.telemetry_disabled {
            errors.push("clean_room.telemetry_disabled must be true".to_string());
        }

        let mut seen_evidence = HashSet::new();
        let mut high_count = 0usize;
        let mut medium_count = 0usize;
        let mut low_count = 0usize;
        let mut unverified_count = 0usize;

        for entry in &self.entries {
            if !is_valid_evidence_id(&entry.evidence_id) {
                errors.push(format!(
                    "Invalid evidence_id '{}': must match EV-[A-Za-z0-9_-]+",
                    entry.evidence_id
                ));
            }
            if !seen_evidence.insert(entry.evidence_id.clone()) {
                errors.push(format!("Duplicate evidence_id '{}'", entry.evidence_id));
            }
            if entry.title.trim().is_empty() {
                errors.push(format!("{} has an empty title", entry.evidence_id));
            }
            if entry.source_ref.trim().is_empty() {
                errors.push(format!("{} has an empty source_ref", entry.evidence_id));
            }
            if entry.observations.is_empty()
                || entry.observations.iter().any(|o| o.trim().is_empty())
            {
                errors.push(format!(
                    "{} must have at least one non-empty observation",
                    entry.evidence_id
                ));
            }
            if let Some(sha) = &entry.fixture_sha256 {
                if !is_valid_sha256_hex(sha) {
                    errors.push(format!(
                        "{} has invalid fixture_sha256 '{}': expected 64 lowercase hex chars",
                        entry.evidence_id, sha
                    ));
                }
            }
            if let Some(range) = &entry.byte_range {
                if range.length == 0 {
                    errors.push(format!(
                        "{} byte_range.length must be greater than 0",
                        entry.evidence_id
                    ));
                }
            }

            let has_falsification = entry
                .falsification_check
                .as_deref()
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);

            match entry.confidence {
                ConfidenceLevel::High => {
                    high_count += 1;
                    if !has_falsification {
                        errors.push(format!(
                            "{} is rated 'high' confidence and must define a falsification_check",
                            entry.evidence_id
                        ));
                    }
                }
                ConfidenceLevel::Medium => {
                    medium_count += 1;
                    if !has_falsification {
                        warnings.push(format!(
                            "{} is rated 'medium' without a falsification_check",
                            entry.evidence_id
                        ));
                    }
                }
                ConfidenceLevel::Low => {
                    low_count += 1;
                    if entry.unknowns.is_empty() {
                        warnings.push(format!(
                            "{} is rated 'low' confidence; quarantine open questions in unknowns",
                            entry.evidence_id
                        ));
                    }
                }
                ConfidenceLevel::Unverified => {
                    unverified_count += 1;
                    if entry.unknowns.is_empty() {
                        errors.push(format!(
                            "{} is 'unverified' and must quarantine the unconfirmed behavior in unknowns",
                            entry.evidence_id
                        ));
                    }
                    warnings.push(format!(
                        "{} remains at confidence 'unverified'",
                        entry.evidence_id
                    ));
                }
            }

            if !entry.unknowns.is_empty() {
                warnings.push(format!(
                    "{} quarantines {} unknown(s)",
                    entry.evidence_id,
                    entry.unknowns.len()
                ));
            }
        }

        if self.entries.is_empty() {
            warnings.push("Ledger contains zero evidence entries".to_string());
        }

        let mut seen_limitations = HashSet::new();
        let mut blocking_limitation_count = 0usize;

        for lim in &self.limitations {
            if !is_valid_limitation_id(&lim.limitation_id) {
                errors.push(format!(
                    "Invalid limitation_id '{}': must match LIM-[A-Za-z0-9_-]+",
                    lim.limitation_id
                ));
            }
            if !seen_limitations.insert(lim.limitation_id.clone()) {
                errors.push(format!("Duplicate limitation_id '{}'", lim.limitation_id));
            }
            if lim.description.trim().is_empty() {
                errors.push(format!("{} has an empty description", lim.limitation_id));
            }
            if lim.mitigation.trim().is_empty() {
                errors.push(format!("{} has an empty mitigation", lim.limitation_id));
            }
            for ev_ref in &lim.related_evidence {
                if !seen_evidence.contains(ev_ref) {
                    errors.push(format!(
                        "{} references unknown evidence_id '{}'",
                        lim.limitation_id, ev_ref
                    ));
                }
            }
            if lim.impact == ImpactLevel::Blocking {
                blocking_limitation_count += 1;
                warnings.push(format!(
                    "{} is marked as blocking: {}",
                    lim.limitation_id, lim.description
                ));
            }
        }

        if let Some(prov) = &self.provenance {
            if prov.observer_id.trim().is_empty() {
                errors.push("provenance.observer_id must not be empty".to_string());
            }
            if prov.separation_mode != "separate_agents" && prov.separation_mode != "logged_phases" {
                errors.push(format!(
                    "provenance.separation_mode '{}' must be 'separate_agents' or 'logged_phases'",
                    prov.separation_mode
                ));
            }
            if let Some(builder) = &prov.builder_id {
                if builder.trim().is_empty() {
                    errors.push("provenance.builder_id must not be empty when provided".to_string());
                } else if prov.separation_mode == "separate_agents"
                    && builder.trim() == prov.observer_id.trim()
                {
                    errors.push(
                        "provenance.separation_mode='separate_agents' requires distinct observer_id and builder_id"
                            .to_string(),
                    );
                }
            }
            if let Some(spec_sha) = &prov.spec_md_sha256 {
                if !is_valid_sha256_hex(spec_sha) {
                    errors.push(format!(
                        "provenance.spec_md_sha256 '{}' must be 64 lowercase hex chars",
                        spec_sha
                    ));
                }
            }
            if prov.builder_received_only_spec == Some(false) {
                errors.push(
                    "provenance.builder_received_only_spec must not be false (builder may only read SPEC.md / SpecManifest)"
                        .to_string(),
                );
            }
            for item in &prov.interop_justifications {
                if item.artifact_or_constant.trim().is_empty() || item.reason.trim().is_empty() {
                    errors.push(
                        "provenance.interop_justifications items require non-empty artifact_or_constant and reason"
                            .to_string(),
                    );
                }
                if let Some(ev_id) = &item.evidence_id {
                    if !seen_evidence.contains(ev_id) {
                        errors.push(format!(
                            "provenance interop justification '{}' references unknown evidence_id '{}'",
                            item.artifact_or_constant, ev_id
                        ));
                    }
                }
            }
            for ev in &prov.phase_log {
                if ev.phase.trim().is_empty() || ev.role.trim().is_empty() || ev.actor_id.trim().is_empty() {
                    errors.push("provenance.phase_log entries require non-empty phase, role, and actor_id".to_string());
                }
            }
        } else {
            warnings.push(
                "Clean-room observer/builder provenance not yet recorded (run `re-evidence set-provenance`)"
                    .to_string(),
            );
        }

        let unknown_count = self.all_unknowns().len();
        let valid = errors.is_empty();
        let strict_ready = valid
            && !self.entries.is_empty()
            && unverified_count == 0
            && blocking_limitation_count == 0
            && (high_count + medium_count) > 0;

        ValidationReport {
            valid,
            strict_ready,
            entry_count: self.entries.len(),
            high_count,
            medium_count,
            low_count,
            unverified_count,
            unknown_count,
            blocking_limitation_count,
            errors,
            warnings,
        }
    }

    /// Validates the ledger and returns a deterministic, SHA-256-sealed snapshot.
    pub fn snapshot(&self) -> Result<SnapshotRecord, EvidenceError> {
        let report = self.validate();
        if !report.valid {
            return Err(EvidenceError::Validation(report.errors));
        }

        let canonical_ledger = self.canonicalize();
        let bytes = serde_json::to_vec(&canonical_ledger)?;
        let digest = Sha256::digest(&bytes);
        let ledger_sha256 = format!("{digest:x}");

        Ok(SnapshotRecord {
            schema_version: canonical_ledger.schema_version.clone(),
            project_name: canonical_ledger.project_name.clone(),
            target_domain: canonical_ledger.target_domain.clone(),
            ledger_sha256,
            entry_count: report.entry_count,
            high_confidence_count: report.high_count,
            medium_confidence_count: report.medium_count,
            unknown_count: report.unknown_count,
            blocking_limitations: report.blocking_limitation_count,
            canonical_ledger,
        })
    }

    /// Computes a structural diff between `self` (baseline) and `updated`.
    pub fn diff(&self, updated: &Self) -> LedgerDiffReport {
        let before_entries: BTreeMap<&str, &EvidenceEntry> = self
            .entries
            .iter()
            .map(|e| (e.evidence_id.as_str(), e))
            .collect();
        let after_entries: BTreeMap<&str, &EvidenceEntry> = updated
            .entries
            .iter()
            .map(|e| (e.evidence_id.as_str(), e))
            .collect();

        let mut added_evidence = Vec::new();
        let mut removed_evidence = Vec::new();
        let mut confidence_changes = Vec::new();

        for id in after_entries.keys() {
            if !before_entries.contains_key(id) {
                added_evidence.push((*id).to_string());
            }
        }
        for id in before_entries.keys() {
            if !after_entries.contains_key(id) {
                removed_evidence.push((*id).to_string());
            }
        }
        for (id, after_entry) in &after_entries {
            if let Some(before_entry) = before_entries.get(id) {
                if before_entry.confidence != after_entry.confidence {
                    confidence_changes.push(ConfidenceChange {
                        evidence_id: (*id).to_string(),
                        before: before_entry.confidence,
                        after: after_entry.confidence,
                    });
                }
            }
        }

        let before_unknowns: BTreeSet<String> = self.all_unknowns().into_iter().collect();
        let after_unknowns: BTreeSet<String> = updated.all_unknowns().into_iter().collect();
        let resolved_unknowns = before_unknowns
            .difference(&after_unknowns)
            .cloned()
            .collect();
        let newly_added_unknowns = after_unknowns
            .difference(&before_unknowns)
            .cloned()
            .collect();

        let before_lims: BTreeSet<&str> = self
            .limitations
            .iter()
            .map(|l| l.limitation_id.as_str())
            .collect();
        let after_lims: BTreeSet<&str> = updated
            .limitations
            .iter()
            .map(|l| l.limitation_id.as_str())
            .collect();
        let added_limitations = after_lims
            .difference(&before_lims)
            .map(|s| (*s).to_string())
            .collect();
        let removed_limitations = before_lims
            .difference(&after_lims)
            .map(|s| (*s).to_string())
            .collect();

        LedgerDiffReport {
            added_evidence,
            removed_evidence,
            confidence_changes,
            resolved_unknowns,
            newly_added_unknowns,
            added_limitations,
            removed_limitations,
        }
    }

    /// Formats a clean human/agent-readable Markdown ledger report.
    pub fn render_markdown(&self) -> String {
        let canonical = self.canonicalize();
        let report = canonical.validate();
        let mut out = String::new();

        out.push_str(&format!("# Evidence Report: {}\n\n", canonical.project_name));
        out.push_str(&format!("- **Target Domain**: `{}`\n", canonical.target_domain));
        out.push_str(&format!(
            "- **Clean-Room Compliant**: `{}`\n",
            canonical.clean_room.is_compliant()
        ));
        out.push_str(&format!(
            "- **Validation**: valid=`{}`, strict_ready=`{}`\n",
            report.valid, report.strict_ready
        ));
        out.push_str(&format!(
            "- **Entries**: {} total (high: {}, medium: {}, low: {}, unverified: {})\n",
            report.entry_count,
            report.high_count,
            report.medium_count,
            report.low_count,
            report.unverified_count
        ));
        out.push_str(&format!(
            "- **Quarantined Unknowns**: {}\n",
            report.unknown_count
        ));
        out.push_str(&format!(
            "- **Blocking Limitations**: {}\n\n",
            report.blocking_limitation_count
        ));

        if let Some(prov) = &canonical.provenance {
            out.push_str("## Clean-Room Observer / Builder Provenance\n\n");
            out.push_str(&format!("- **Separation Mode**: `{}`\n", prov.separation_mode));
            out.push_str(&format!("- **Observer**: `{}`\n", escape_md(&prov.observer_id)));
            if let Some(builder) = &prov.builder_id {
                out.push_str(&format!("- **Builder**: `{}`\n", escape_md(builder)));
            }
            if let Some(sha) = &prov.spec_md_sha256 {
                out.push_str(&format!("- **SPEC SHA-256**: `{sha}`\n"));
            }
            if let Some(only_spec) = prov.builder_received_only_spec {
                out.push_str(&format!("- **Builder Received Only Spec**: `{only_spec}`\n"));
            }
            if !prov.handoff_notes.trim().is_empty() {
                out.push_str(&format!("- **Handoff Notes**: {}\n", escape_md(&prov.handoff_notes)));
            }
            if !prov.transformation_notes.trim().is_empty() {
                out.push_str(&format!(
                    "- **Transformation Notes**: {}\n",
                    escape_md(&prov.transformation_notes)
                ));
            }
            if !prov.interop_justifications.is_empty() {
                out.push_str("- **Justified Interoperability Facts**:\n");
                for item in &prov.interop_justifications {
                    out.push_str(&format!(
                        "  - `{}` — {}\n",
                        escape_md(&item.artifact_or_constant),
                        escape_md(&item.reason)
                    ));
                }
            }
            if !prov.phase_log.is_empty() {
                out.push_str("- **Logged Phases**:\n");
                for ev in &prov.phase_log {
                    out.push_str(&format!(
                        "  - `{}` (`{}` / `{}`): {}\n",
                        escape_md(&ev.phase),
                        escape_md(&ev.role),
                        escape_md(&ev.actor_id),
                        escape_md(&ev.notes)
                    ));
                }
            }
            out.push('\n');
        }

        out.push_str("## Evidence Entries\n\n");
        if canonical.entries.is_empty() {
            out.push_str("_No evidence entries recorded._\n\n");
        } else {
            out.push_str(
                "| ID | Confidence | Source Type | Title | Falsification Check | Unknowns |\n",
            );
            out.push_str("| :--- | :--- | :--- | :--- | :--- | :--- |\n");
            for entry in &canonical.entries {
                let unknowns = if entry.unknowns.is_empty() {
                    "None".to_string()
                } else {
                    entry.unknowns.join("; ")
                };
                let falsification = entry
                    .falsification_check
                    .as_deref()
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or("None");
                out.push_str(&format!(
                    "| {} | `{}` | `{}` | {} | {} | {} |\n",
                    entry.evidence_id,
                    entry.confidence,
                    entry.source_type,
                    escape_md(&entry.title),
                    escape_md(falsification),
                    escape_md(&unknowns)
                ));
            }
            out.push('\n');
        }

        out.push_str("## Quarantined Unknowns\n\n");
        let all_unknowns = canonical.all_unknowns();
        if all_unknowns.is_empty() {
            out.push_str("_None._\n\n");
        } else {
            for u in &all_unknowns {
                out.push_str(&format!("- {}\n", escape_md(u)));
            }
            out.push('\n');
        }

        out.push_str("## Limitations\n\n");
        if canonical.limitations.is_empty() {
            out.push_str("_No limitations recorded._\n");
        } else {
            out.push_str("| ID | Impact | Description | Mitigation |\n");
            out.push_str("| :--- | :--- | :--- | :--- |\n");
            for lim in &canonical.limitations {
                out.push_str(&format!(
                    "| {} | `{}` | {} | {} |\n",
                    lim.limitation_id,
                    lim.impact,
                    escape_md(&lim.description),
                    escape_md(&lim.mitigation)
                ));
            }
        }

        out
    }
}

/// Result of merging multiple clean-room evidence ledgers for multi-target blending.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MergedLedgerResult {
    pub ledger: EvidenceLedger,
    /// Per-source map from original `EV-*` ID to merged `EV-T<n>-*` ID.
    pub id_maps: Vec<BTreeMap<String, String>>,
}

/// Merges one or more clean-room evidence ledgers into a unified ledger, scoping IDs by source
/// target to prevent collisions while preserving `source_target`, limitations, and unknowns.
pub fn merge_ledgers(
    sources: &[(&str, &EvidenceLedger)],
    project_name: impl Into<String>,
    target_domain: impl Into<String>,
) -> Result<MergedLedgerResult, EvidenceError> {
    if sources.is_empty() {
        return Err(EvidenceError::Validation(vec![
            "merge_ledgers requires at least one source ledger".to_string(),
        ]));
    }

    let mut merged = EvidenceLedger::new(project_name, target_domain);
    let mut id_maps = Vec::with_capacity(sources.len());

    for (idx, (source_label, ledger)) in sources.iter().enumerate() {
        let report = ledger.validate();
        if !report.valid {
            return Err(EvidenceError::Validation(report.errors));
        }

        let mut map = BTreeMap::new();
        let target_tag = format!("T{}", idx + 1);

        for entry in &ledger.entries {
            let suffix = entry
                .evidence_id
                .strip_prefix("EV-")
                .unwrap_or(&entry.evidence_id);
            let new_id = if sources.len() == 1 {
                entry.evidence_id.clone()
            } else {
                format!("EV-{target_tag}-{suffix}")
            };
            map.insert(entry.evidence_id.clone(), new_id.clone());

            let mut cloned = entry.clone();
            cloned.evidence_id = new_id;
            if cloned.source_target.is_none() {
                cloned.source_target = Some((*source_label).to_string());
            }
            merged.add_entry(cloned)?;
        }

        for lim in &ledger.limitations {
            let lim_suffix = lim
                .limitation_id
                .strip_prefix("LIM-")
                .unwrap_or(&lim.limitation_id);
            let new_lim_id = if sources.len() == 1 {
                lim.limitation_id.clone()
            } else {
                format!("LIM-{target_tag}-{lim_suffix}")
            };
            let mut cloned_lim = lim.clone();
            cloned_lim.limitation_id = new_lim_id;
            cloned_lim.related_evidence = cloned_lim
                .related_evidence
                .iter()
                .map(|old| map.get(old).cloned().unwrap_or_else(|| old.clone()))
                .collect();
            merged.add_limitation(cloned_lim)?;
        }

        for unk in &ledger.unknowns {
            let scoped = if sources.len() == 1 {
                unk.clone()
            } else {
                format!("[{source_label}] {unk}")
            };
            if !merged.unknowns.contains(&scoped) {
                merged.unknowns.push(scoped);
            }
        }

        id_maps.push(map.clone());

        if let Some(src_prov) = &ledger.provenance {
            let dst = merged.provenance.get_or_insert_with(|| CleanRoomProvenance {
                observer_id: src_prov.observer_id.clone(),
                builder_id: src_prov.builder_id.clone(),
                separation_mode: "logged_phases".to_string(),
                spec_md_sha256: src_prov.spec_md_sha256.clone(),
                builder_received_only_spec: src_prov.builder_received_only_spec,
                handoff_notes: src_prov.handoff_notes.clone(),
                transformation_notes: src_prov.transformation_notes.clone(),
                interop_justifications: Vec::new(),
                phase_log: Vec::new(),
            });
            for ij in &src_prov.interop_justifications {
                let mut mapped = ij.clone();
                mapped.evidence_id = mapped
                    .evidence_id
                    .as_ref()
                    .and_then(|old| map.get(old).cloned());
                if !dst.interop_justifications.contains(&mapped) {
                    dst.interop_justifications.push(mapped);
                }
            }
            for ev in &src_prov.phase_log {
                dst.phase_log.push(ev.clone());
            }
        }
    }

    Ok(MergedLedgerResult {
        ledger: merged.canonicalize(),
        id_maps,
    })
}

/// Validates evidence identifier format (`EV-...`).
pub fn is_valid_evidence_id(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("EV-") else {
        return false;
    };
    !rest.is_empty()
        && rest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Validates limitation identifier format (`LIM-...`).
pub fn is_valid_limitation_id(id: &str) -> bool {
    let Some(rest) = id.strip_prefix("LIM-") else {
        return false;
    };
    !rest.is_empty()
        && rest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
}

/// Validates lowercase 64-character SHA-256 hex digest strings.
pub fn is_valid_sha256_hex(digest: &str) -> bool {
    digest.len() == 64
        && digest
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn escape_md(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', " ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_entry(id: &str, confidence: ConfidenceLevel) -> EvidenceEntry {
        EvidenceEntry {
            evidence_id: id.to_string(),
            title: "Magic header identification".to_string(),
            source_type: SourceType::BinaryFixture,
            source_ref: "fixtures/sample.bin#0..8".to_string(),
            source_target: None,
            confidence,
            observations: vec!["Starts with ASCII magic 'PFRM'".to_string()],
            falsification_check: Some(
                "Flip byte 0 and confirm decoder rejects magic mismatch".to_string(),
            ),
            unknowns: vec![],
            fixture_sha256: Some("a".repeat(64)),
            byte_range: Some(ByteRange {
                offset: 0,
                length: 8,
            }),
            tags: vec!["header".to_string()],
        }
    }

    #[test]
    fn validates_compliant_ledger_and_deterministic_snapshot() {
        let mut ledger_a = EvidenceLedger::new("pulseframe", "audio-container");
        ledger_a
            .add_entry(sample_entry("EV-002", ConfidenceLevel::Medium))
            .unwrap();
        ledger_a
            .add_entry(sample_entry("EV-001", ConfidenceLevel::High))
            .unwrap();

        let mut ledger_b = EvidenceLedger::new("pulseframe", "audio-container");
        ledger_b
            .add_entry(sample_entry("EV-001", ConfidenceLevel::High))
            .unwrap();
        ledger_b
            .add_entry(sample_entry("EV-002", ConfidenceLevel::Medium))
            .unwrap();

        let report = ledger_a.validate();
        assert!(report.valid);
        assert!(report.strict_ready);
        assert_eq!(report.high_count, 1);
        assert_eq!(report.medium_count, 1);

        let snap_a = ledger_a.snapshot().unwrap();
        let snap_b = ledger_b.snapshot().unwrap();
        assert_eq!(snap_a.ledger_sha256, snap_b.ledger_sha256);
    }

    #[test]
    fn rejects_high_confidence_without_falsification_and_unverified_without_unknowns() {
        let mut ledger = EvidenceLedger::new("strict", "binary");
        ledger
            .add_entry(EvidenceEntry {
                evidence_id: "EV-001".to_string(),
                title: "Guessed offset".to_string(),
                source_type: SourceType::BinaryFixture,
                source_ref: "sample.bin#0..4".to_string(),
                source_target: None,
                confidence: ConfidenceLevel::High,
                observations: vec!["Magic bytes observed".to_string()],
                falsification_check: None,
                unknowns: vec![],
                fixture_sha256: None,
                byte_range: None,
                tags: vec![],
            })
            .unwrap();
        ledger
            .add_entry(EvidenceEntry {
                evidence_id: "EV-002".to_string(),
                title: "Opaque trailer".to_string(),
                source_type: SourceType::BinaryFixture,
                source_ref: "sample.bin#64..68".to_string(),
                source_target: None,
                confidence: ConfidenceLevel::Unverified,
                observations: vec!["Trailing 4 bytes vary".to_string()],
                falsification_check: None,
                unknowns: vec![],
                fixture_sha256: None,
                byte_range: None,
                tags: vec![],
            })
            .unwrap();

        let report = ledger.validate();
        assert!(!report.valid);
        assert!(report
            .errors
            .iter()
            .any(|e| e.contains("EV-001") && e.contains("falsification_check")));
        assert!(report
            .errors
            .iter()
            .any(|e| e.contains("EV-002") && e.contains("unknowns")));
    }

    #[test]
    fn diffs_ledgers_for_promotions_and_resolved_unknowns() {
        let mut before = EvidenceLedger::new("pulseframe", "container");
        let mut ev1 = sample_entry("EV-001", ConfidenceLevel::Low);
        ev1.unknowns = vec!["Whether flags bit 1 marks 96 kHz".to_string()];
        before.add_entry(ev1).unwrap();

        let mut after = EvidenceLedger::new("pulseframe", "container");
        after
            .add_entry(sample_entry("EV-001", ConfidenceLevel::High))
            .unwrap();
        after
            .add_entry(sample_entry("EV-002", ConfidenceLevel::Medium))
            .unwrap();

        let diff = before.diff(&after);
        assert_eq!(diff.added_evidence, vec!["EV-002"]);
        assert_eq!(diff.confidence_changes.len(), 1);
        assert_eq!(diff.confidence_changes[0].before, ConfidenceLevel::Low);
        assert_eq!(diff.confidence_changes[0].after, ConfidenceLevel::High);
        assert_eq!(
            diff.resolved_unknowns,
            vec!["Whether flags bit 1 marks 96 kHz"]
        );
    }

    #[test]
    fn validates_limitation_cross_references() {
        let mut ledger = EvidenceLedger::new("pulseframe", "container");
        ledger
            .add_entry(sample_entry("EV-001", ConfidenceLevel::High))
            .unwrap();
        ledger
            .add_limitation(LimitationEntry {
                limitation_id: "LIM-001".to_string(),
                description: "Trailing CRC variant not yet tested".to_string(),
                impact: ImpactLevel::Degraded,
                related_evidence: vec!["EV-999".to_string()],
                mitigation: "Reject unknown chunk tags".to_string(),
            })
            .unwrap();

        let report = ledger.validate();
        assert!(!report.valid);
        assert!(report
            .errors
            .iter()
            .any(|err| err.contains("unknown evidence_id 'EV-999'")));
    }

    #[test]
    fn merges_multiple_ledgers_and_supports_custom_feature_source() {
        let mut a = EvidenceLedger::new("target-a", "audio");
        a.add_entry(sample_entry("EV-001", ConfidenceLevel::High))
            .unwrap();

        let mut b = EvidenceLedger::new("target-b", "tempo");
        let mut custom = sample_entry("EV-001", ConfidenceLevel::High);
        custom.source_type = SourceType::CustomFeature;
        b.add_entry(custom).unwrap();

        let merged = merge_ledgers(
            &[("target-a", &a), ("target-b", &b)],
            "studio-blend",
            "blended-audio",
        )
        .unwrap();
        assert_eq!(merged.ledger.entries.len(), 2);
        assert_eq!(merged.id_maps[0].get("EV-001").unwrap(), "EV-T1-001");
        assert_eq!(merged.id_maps[1].get("EV-001").unwrap(), "EV-T2-001");
        assert!(merged.ledger.validate().strict_ready);
    }

    #[test]
    fn validates_observer_builder_provenance_and_interop_justifications() {
        let mut ledger = EvidenceLedger::new("os-clean", "disk-image");
        ledger
            .add_entry(sample_entry("EV-001", ConfidenceLevel::High))
            .unwrap();
        ledger.provenance = Some(CleanRoomProvenance {
            observer_id: "observer-agent".to_string(),
            builder_id: Some("observer-agent".to_string()),
            separation_mode: "separate_agents".to_string(),
            spec_md_sha256: Some("a".repeat(64)),
            builder_received_only_spec: Some(true),
            handoff_notes: "SPEC.md handoff".to_string(),
            transformation_notes: "Renamed CLI and rewritten help copy".to_string(),
            interop_justifications: vec![InteropJustification {
                artifact_or_constant: "55aa".to_string(),
                reason: "Standard x86 MBR boot sector signature at offset 510".to_string(),
                evidence_id: Some("EV-001".to_string()),
            }],
            phase_log: vec![ProvenanceEvent {
                phase: "observer".to_string(),
                role: "observer".to_string(),
                actor_id: "observer-agent".to_string(),
                input_refs: vec!["sample_a.img".to_string()],
                output_refs: vec!["SPEC.md".to_string()],
                recorded_at_utc: None,
                notes: "Observed layout without decompilation".to_string(),
            }],
        });

        let invalid = ledger.validate();
        assert!(!invalid.valid);
        assert!(invalid
            .errors
            .iter()
            .any(|e| e.contains("distinct observer_id and builder_id")));

        ledger.provenance.as_mut().unwrap().builder_id = Some("builder-agent".to_string());
        let valid = ledger.validate();
        assert!(valid.valid);
        assert!(valid.strict_ready);
        let md = ledger.render_markdown();
        assert!(md.contains("Clean-Room Observer / Builder Provenance"));
        assert!(md.contains("55aa"));
    }
}

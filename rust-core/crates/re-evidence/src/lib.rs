//! Clean-room evidence ledger, validation, deterministic snapshots, and limitation tracking.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fmt;
use std::fs;
use std::path::Path;
use std::str::FromStr;
use thiserror::Error;

/// Current supported schema version for ArtCraft-REA evidence ledgers.
pub const EVIDENCE_SCHEMA_VERSION: &str = "1.0";

/// Errors produced by evidence ledger loading, validation, and snapshot creation.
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfidenceLevel {
    Confirmed,
    Inferred,
    Hypothesis,
    Unverified,
}

impl fmt::Display for ConfidenceLevel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Confirmed => "confirmed",
            Self::Inferred => "inferred",
            Self::Hypothesis => "hypothesis",
            Self::Unverified => "unverified",
        };
        f.write_str(label)
    }
}

impl FromStr for ConfidenceLevel {
    type Err = EvidenceError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_ascii_lowercase().as_str() {
            "confirmed" => Ok(Self::Confirmed),
            "inferred" => Ok(Self::Inferred),
            "hypothesis" => Ok(Self::Hypothesis),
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
}

impl fmt::Display for SourceType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::PublicSpec => "public_spec",
            Self::BlackBoxOutput => "black_box_output",
            Self::BinaryFixture => "binary_fixture",
            Self::ProtocolCapture => "protocol_capture",
            Self::DifferentialTest => "differential_test",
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
            other => Err(EvidenceError::InvalidEnum {
                kind: "source_type",
                value: other.to_string(),
            }),
        }
    }
}

/// Severity classification for known limitations.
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

/// Individual verifiable clean-room finding.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceEntry {
    pub evidence_id: String,
    pub title: String,
    pub source_type: SourceType,
    pub source_ref: String,
    pub confidence: ConfidenceLevel,
    pub observations: Vec<String>,
    #[serde(default)]
    pub unresolved_unknowns: Vec<String>,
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

/// Top-level clean-room evidence manifest.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EvidenceLedger {
    pub schema_version: String,
    pub project_name: String,
    pub target_domain: String,
    pub clean_room: CleanRoomGuard,
    #[serde(default)]
    pub entries: Vec<EvidenceEntry>,
    #[serde(default)]
    pub limitations: Vec<LimitationEntry>,
}

/// Structured result of validating an `EvidenceLedger`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ValidationReport {
    pub valid: bool,
    pub strict_ready: bool,
    pub entry_count: usize,
    pub confirmed_count: usize,
    pub inferred_count: usize,
    pub hypothesis_count: usize,
    pub unverified_count: usize,
    pub unresolved_unknown_count: usize,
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
    pub confirmed_count: usize,
    pub unresolved_unknown_count: usize,
    pub blocking_limitations: usize,
    pub canonical_ledger: EvidenceLedger,
}

impl EvidenceLedger {
    /// Creates a new clean-room ledger with enforced compliance flags.
    pub fn new(project_name: impl Into<String>, target_domain: impl Into<String>) -> Self {
        Self {
            schema_version: EVIDENCE_SCHEMA_VERSION.to_string(),
            project_name: project_name.into(),
            target_domain: target_domain.into(),
            clean_room: CleanRoomGuard::enforced(),
            entries: Vec::new(),
            limitations: Vec::new(),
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

    /// Checks whether a given `EV-*` identifier exists in the ledger.
    pub fn contains_evidence_id(&self, id: &str) -> bool {
        self.entries.iter().any(|entry| entry.evidence_id == id)
    }

    /// Returns a canonically sorted copy for deterministic serialization and hashing.
    pub fn canonicalize(&self) -> Self {
        let mut copy = self.clone();
        for entry in &mut copy.entries {
            entry.tags.sort();
            entry.tags.dedup();
        }
        copy.entries
            .sort_by(|a, b| a.evidence_id.cmp(&b.evidence_id));

        for lim in &mut copy.limitations {
            lim.related_evidence.sort();
            lim.related_evidence.dedup();
        }
        copy.limitations
            .sort_by(|a, b| a.limitation_id.cmp(&b.limitation_id));
        copy
    }

    /// Validates schema integrity, clean-room assertions, and cross-references.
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
        let mut confirmed_count = 0usize;
        let mut inferred_count = 0usize;
        let mut hypothesis_count = 0usize;
        let mut unverified_count = 0usize;
        let mut unresolved_unknown_count = 0usize;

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

            match entry.confidence {
                ConfidenceLevel::Confirmed => confirmed_count += 1,
                ConfidenceLevel::Inferred => inferred_count += 1,
                ConfidenceLevel::Hypothesis => {
                    hypothesis_count += 1;
                    warnings.push(format!(
                        "{} remains at confidence 'hypothesis'",
                        entry.evidence_id
                    ));
                }
                ConfidenceLevel::Unverified => {
                    unverified_count += 1;
                    warnings.push(format!(
                        "{} remains at confidence 'unverified'",
                        entry.evidence_id
                    ));
                }
            }

            unresolved_unknown_count += entry.unresolved_unknowns.len();
            if !entry.unresolved_unknowns.is_empty() {
                warnings.push(format!(
                    "{} lists {} unresolved unknown(s)",
                    entry.evidence_id,
                    entry.unresolved_unknowns.len()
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

        let valid = errors.is_empty();
        let strict_ready = valid
            && !self.entries.is_empty()
            && unverified_count == 0
            && blocking_limitation_count == 0;

        ValidationReport {
            valid,
            strict_ready,
            entry_count: self.entries.len(),
            confirmed_count,
            inferred_count,
            hypothesis_count,
            unverified_count,
            unresolved_unknown_count,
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
            confirmed_count: report.confirmed_count,
            unresolved_unknown_count: report.unresolved_unknown_count,
            blocking_limitations: report.blocking_limitation_count,
            canonical_ledger,
        })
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
            "- **Entries**: {} total (confirmed: {}, inferred: {}, hypothesis: {}, unverified: {})\n",
            report.entry_count,
            report.confirmed_count,
            report.inferred_count,
            report.hypothesis_count,
            report.unverified_count
        ));
        out.push_str(&format!(
            "- **Unresolved Unknowns**: {}\n",
            report.unresolved_unknown_count
        ));
        out.push_str(&format!(
            "- **Blocking Limitations**: {}\n\n",
            report.blocking_limitation_count
        ));

        out.push_str("## Evidence Entries\n\n");
        if canonical.entries.is_empty() {
            out.push_str("_No evidence entries recorded._\n\n");
        } else {
            out.push_str("| ID | Confidence | Source Type | Title | Source Ref | Unknowns |\n");
            out.push_str("| :--- | :--- | :--- | :--- | :--- | :--- |\n");
            for entry in &canonical.entries {
                let unknowns = if entry.unresolved_unknowns.is_empty() {
                    "None".to_string()
                } else {
                    entry.unresolved_unknowns.join("; ")
                };
                out.push_str(&format!(
                    "| {} | `{}` | `{}` | {} | `{}` | {} |\n",
                    entry.evidence_id,
                    entry.confidence,
                    entry.source_type,
                    escape_md(&entry.title),
                    escape_md(&entry.source_ref),
                    escape_md(&unknowns)
                ));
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
            confidence,
            observations: vec!["Starts with ASCII magic 'PFRM'".to_string()],
            unresolved_unknowns: vec![],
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
        let mut ledger_a = EvidenceLedger::new("pulseframe", "telemetry-free-container");
        ledger_a
            .add_entry(sample_entry("EV-002", ConfidenceLevel::Inferred))
            .unwrap();
        ledger_a
            .add_entry(sample_entry("EV-001", ConfidenceLevel::Confirmed))
            .unwrap();

        let mut ledger_b = EvidenceLedger::new("pulseframe", "telemetry-free-container");
        ledger_b
            .add_entry(sample_entry("EV-001", ConfidenceLevel::Confirmed))
            .unwrap();
        ledger_b
            .add_entry(sample_entry("EV-002", ConfidenceLevel::Inferred))
            .unwrap();

        let report = ledger_a.validate();
        assert!(report.valid);
        assert!(report.strict_ready);
        assert_eq!(report.confirmed_count, 1);
        assert_eq!(report.inferred_count, 1);

        let snap_a = ledger_a.snapshot().unwrap();
        let snap_b = ledger_b.snapshot().unwrap();
        assert_eq!(snap_a.ledger_sha256, snap_b.ledger_sha256);
    }

    #[test]
    fn rejects_non_clean_room_or_invalid_ids() {
        let mut ledger = EvidenceLedger::new("bad", "binary");
        ledger.clean_room.no_drm_bypass = false;
        ledger
            .add_entry(EvidenceEntry {
                evidence_id: "BAD-1".to_string(),
                title: String::new(),
                source_type: SourceType::PublicSpec,
                source_ref: String::new(),
                confidence: ConfidenceLevel::Unverified,
                observations: vec![],
                unresolved_unknowns: vec!["Unknown flags".to_string()],
                fixture_sha256: Some("not-hex".to_string()),
                byte_range: None,
                tags: vec![],
            })
            .unwrap();

        let report = ledger.validate();
        assert!(!report.valid);
        assert!(!report.strict_ready);
        assert!(report.errors.len() >= 5);
    }

    #[test]
    fn validates_limitation_cross_references() {
        let mut ledger = EvidenceLedger::new("pulseframe", "container");
        ledger
            .add_entry(sample_entry("EV-001", ConfidenceLevel::Confirmed))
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
}

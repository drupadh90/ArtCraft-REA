//! Clean-room executable capability registry and explicitly quarantined unknowns.

use crate::error::CleanRoomError;

/// Telemetry is strictly disabled across all ArtCraft-REA generated crates.
pub const ZERO_TELEMETRY: bool = true;

/// Metadata describing a clean-room reconstructed capability.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CapabilityDescriptor {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub evidence_ids: &'static [&'static str],
}

/// Structured output returned when executing a verified clean-room capability.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityOutcome {
    pub id: &'static str,
    pub name: &'static str,
    pub ok: bool,
    pub summary: String,
}

/// Verified capabilities implemented from clean-room specifications.
pub const CAPABILITIES: &[CapabilityDescriptor] = &[
    CapabilityDescriptor {
        id: "CAP-001",
        name: "parse_pulseframe",
        description: "Safely parse PFRM headers, size/count invariants, and FourCC+u32 TLV chunks",
        evidence_ids: &["EV-001", "EV-002", "EV-003"],
    },
    CapabilityDescriptor {
        id: "CAP-002",
        name: "encode_pulseframe",
        description: "Deterministically encode PFRM headers and chunks with updated length and chunk count",
        evidence_ids: &["EV-001", "EV-002", "EV-003"],
    },
    CapabilityDescriptor {
        id: "CAP-003",
        name: "batch_validate_parallel",
        description: "Parse and verify multiple .pfrm containers concurrently via rayon",
        evidence_ids: &["EV-002", "EV-003"],
    },
];

/// Unverified fields, flags, or edges quarantined from the specification.
pub const QUARANTINED_UNKNOWNS: &[&str] = &[
    "Flags bits 0 and 2..15 outside bit 1 remain unobserved in minimal exports",
    "Optional trailing CRC32 checksum chunk format in extended files remains unverified",
];

/// Looks up capability metadata by `id` or `name`.
pub fn find_capability(name_or_id: &str) -> Option<CapabilityDescriptor> {
    CAPABILITIES.iter().copied().find(|c| c.name == name_or_id || c.id == name_or_id)
}

/// Executes verified capability `CAP-001`: Safely parse PFRM headers, size/count invariants, and FourCC+u32 TLV chunks
pub fn run_parse_pulseframe(input: &[u8]) -> Result<CapabilityOutcome, CleanRoomError> {
    let doc = crate::format::parse_bytes(input)?;
    Ok(CapabilityOutcome { id: "CAP-001", name: "parse_pulseframe", ok: true, summary: format!("parsed header {:?} from {} byte(s)", doc.header, input.len()) })
}

/// Executes verified capability `CAP-002`: Deterministically encode PFRM headers and chunks with updated length and chunk count
pub fn run_encode_pulseframe(input: &[u8]) -> Result<CapabilityOutcome, CleanRoomError> {
    let doc = crate::format::parse_bytes(input)?;
    let encoded = doc.encode();
    let verified = crate::format::parse_bytes(&encoded)?;
    Ok(CapabilityOutcome { id: "CAP-002", name: "encode_pulseframe", ok: true, summary: format!("round-tripped {} bytes cleanly ({:?})", encoded.len(), verified.header) })
}

/// Executes verified capability `CAP-003`: Parse and verify multiple .pfrm containers concurrently via rayon
pub fn run_batch_validate_parallel(input: &[u8]) -> Result<CapabilityOutcome, CleanRoomError> {
    let results = crate::format::parse_many_parallel(&[input]);
    match results.into_iter().next() {
        Some(Ok(doc)) => Ok(CapabilityOutcome { id: "CAP-003", name: "batch_validate_parallel", ok: true, summary: format!("parallel-verified {} input bytes ({:?})", input.len(), doc.header) }),
        Some(Err(err)) => Err(err),
        None => Err(CleanRoomError::UnexpectedEof { offset: 0, needed: 1, available: 0 }),
    }
}

/// Dispatches a verified capability by Rust `name` or `CAP-*` ID.
pub fn execute_capability(name_or_id: &str, input: &[u8]) -> Result<CapabilityOutcome, CleanRoomError> {
    match name_or_id {
        "parse_pulseframe" | "CAP-001" => run_parse_pulseframe(input),
        "encode_pulseframe" | "CAP-002" => run_encode_pulseframe(input),
        "batch_validate_parallel" | "CAP-003" => run_batch_validate_parallel(input),
        other => Err(CleanRoomError::UnknownCapability(other.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_room_invariants_hold() {
        assert!(ZERO_TELEMETRY);
        assert_eq!(CAPABILITIES.len(), 3);
        assert!(matches!(execute_capability("__missing__", b""), Err(CleanRoomError::UnknownCapability(_))));
    }
}

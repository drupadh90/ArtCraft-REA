//! Clean-room capability registry and explicitly quarantined unknowns.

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

/// Verified capabilities implemented from clean-room specifications.
pub const CAPABILITIES: &[CapabilityDescriptor] = &[
    CapabilityDescriptor {
        id: "CAP-001",
        name: "parse_pulseframe",
        description: "Safely parse PFRM headers, size/count invariants, and FourCC+u32 TLV chunks",
        evidence_ids: &["EV-T1-001", "EV-T1-002", "EV-T1-003"],
    },
    CapabilityDescriptor {
        id: "CAP-002",
        name: "encode_pulseframe",
        description: "Deterministically encode PFRM headers and chunks with updated length and chunk count",
        evidence_ids: &["EV-T1-001", "EV-T1-002", "EV-T1-003"],
    },
    CapabilityDescriptor {
        id: "CAP-BG-001",
        name: "snap_tempo_grid",
        description: "Quantize audio cue markers onto a deterministic BPM sample grid",
        evidence_ids: &["EV-T2-001"],
    },
];

/// Unverified fields, flags, or edges quarantined from the specification.
pub const QUARANTINED_UNKNOWNS: &[&str] = &[
    "[pulseframe-rs] Flags bits 0 and 2..15 outside bit 1 remain unobserved in minimal exports",
    "[pulseframe-rs] Optional trailing CRC32 checksum chunk format in extended files remains unverified",
    "[beatgrid-rs] Triplet swing curve interpolation beyond linear offset remains unverified",
];

/// Clean-room capability `CAP-001`: Safely parse PFRM headers, size/count invariants, and FourCC+u32 TLV chunks
pub fn parse_pulseframe_descriptor() -> CapabilityDescriptor {
    CAPABILITIES.iter().copied().find(|c| c.id == "CAP-001").expect("static capability")
}

/// Clean-room capability `CAP-002`: Deterministically encode PFRM headers and chunks with updated length and chunk count
pub fn encode_pulseframe_descriptor() -> CapabilityDescriptor {
    CAPABILITIES.iter().copied().find(|c| c.id == "CAP-002").expect("static capability")
}

/// Clean-room capability `CAP-BG-001`: Quantize audio cue markers onto a deterministic BPM sample grid
pub fn snap_tempo_grid_descriptor() -> CapabilityDescriptor {
    CAPABILITIES.iter().copied().find(|c| c.id == "CAP-BG-001").expect("static capability")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_room_invariants_hold() {
        assert!(ZERO_TELEMETRY);
        assert_eq!(CAPABILITIES.len(), 3);
    }
}

//! Clean-room capability registry and explicit unresolved unknowns.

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
        description: "Safely parse PFRM headers and FourCC+u32 TLV chunks with bounds checking",
        evidence_ids: &["EV-001", "EV-002", "EV-003"],
    },
    CapabilityDescriptor {
        id: "CAP-002",
        name: "encode_pulseframe",
        description: "Deterministically encode PFRM headers and chunks for clean-room round-trip export",
        evidence_ids: &["EV-001", "EV-002", "EV-003"],
    },
    CapabilityDescriptor {
        id: "CAP-003",
        name: "batch_validate_parallel",
        description: "Parse and verify multiple .pfrm containers concurrently via rayon",
        evidence_ids: &["EV-002", "EV-003"],
    },
];

/// Unresolved unknowns carried forward transparently from the specification.
pub const UNRESOLVED_UNKNOWNS: &[&str] = &[
    "Bit definitions inside flags field beyond bit 1 (stereo/96k marker)",
    "Optional trailing CRC32 checksum chunk presence in extended files",
];

/// Clean-room capability `CAP-001`: Safely parse PFRM headers and FourCC+u32 TLV chunks with bounds checking
pub fn parse_pulseframe_descriptor() -> CapabilityDescriptor {
    CAPABILITIES.iter().copied().find(|c| c.id == "CAP-001").expect("static capability")
}

/// Clean-room capability `CAP-002`: Deterministically encode PFRM headers and chunks for clean-room round-trip export
pub fn encode_pulseframe_descriptor() -> CapabilityDescriptor {
    CAPABILITIES.iter().copied().find(|c| c.id == "CAP-002").expect("static capability")
}

/// Clean-room capability `CAP-003`: Parse and verify multiple .pfrm containers concurrently via rayon
pub fn batch_validate_parallel_descriptor() -> CapabilityDescriptor {
    CAPABILITIES.iter().copied().find(|c| c.id == "CAP-003").expect("static capability")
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

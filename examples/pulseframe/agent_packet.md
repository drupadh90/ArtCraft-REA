# ArtCraft-REA Clean-Room Builder Packet

> **Firewall Rule**: Implement ONLY from the verified specification and clean-room evidence below. Do not inspect or copy proprietary source code, do not bypass DRM or licensing, and keep all generated code 100% Rust with zero telemetry.

- **Gate Status**: `PASS`
- **Strict Readiness**: `True`

# Evidence Report: pulseframe

- **Target Domain**: `audio-container`
- **Clean-Room Compliant**: `true`
- **Validation**: valid=`true`, strict_ready=`true`
- **Entries**: 3 total (confirmed: 2, inferred: 1, hypothesis: 0, unverified: 0)
- **Unresolved Unknowns**: 2
- **Blocking Limitations**: 0

## Evidence Entries

| ID | Confidence | Source Type | Title | Source Ref | Unknowns |
| :--- | :--- | :--- | :--- | :--- | :--- |
| EV-001 | `confirmed` | `binary_fixture` | Magic header PFRM, version=1, and flags u16 LE | `examples/pulseframe/fixtures/minimal.pfrm#0..8` | None |
| EV-002 | `confirmed` | `differential_test` | Declared total file length and chunk count in header bytes 8..16 | `examples/pulseframe/packets/infer.json#length_hypotheses` | None |
| EV-003 | `inferred` | `differential_test` | FourCC + u32 LE TLV chunk sequence beginning at offset 16 | `examples/pulseframe/packets/infer.json#tlv_hypotheses` | Bit definitions inside flags field beyond bit 1 (stereo/96k marker); Optional trailing CRC32 checksum chunk presence in extended files |

## Limitations

| ID | Impact | Description | Mitigation |
| :--- | :--- | :--- | :--- |
| LIM-001 | `degraded` | Extended trailer CRC32 and full flags bitmask semantics are unverified in minimal exports | Preserve unknown flags verbatim and reject out-of-bounds or non-ASCII chunk tags |

## Target Rust Specification Summary

- **Crate**: `pulseframe-rs` (`library_and_cli`)
- **Use Rayon**: `True`
- **Required Evidence IDs**: `EV-001, EV-002, EV-003`
- **Format**: `PulseFrame` (endianness=`little`, has_chunks=`True`)
- **Spec Unresolved Unknowns**:
  - Bit definitions inside flags field beyond bit 1 (stereo/96k marker)
  - Optional trailing CRC32 checksum chunk presence in extended files

## Safe Inspection Highlights

- `minimal.inspect.json`: size=76B, sha256=`3c95b2b180f56fd96341bd3b24976f71bb953ceb57018ab9f46d522a75d55d08`, signatures=`custom/unknown`, classification=`structured_binary`, entropy=4.945
- `stereo_96k.inspect.json`: size=104B, sha256=`f0e007dea05d70fa223b7d8a5830ac4f0f22573a01615c5dfe0ec14918b36b40`, signatures=`custom/unknown`, classification=`structured_binary`, entropy=5.4385

## Builder Verification Checklist
1. Preserve clear module boundaries (`error.rs`, `format.rs`, `capabilities.rs`, `lib.rs`).
2. Ensure `cargo test` passes with round-trip, malformed-input, and boundary unit tests.
3. Keep telemetry disabled (`ZERO_TELEMETRY == true`) and document unresolved unknowns.

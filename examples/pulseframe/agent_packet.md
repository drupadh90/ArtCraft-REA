# ArtCraft-REA Clean-Room Builder Packet

> **Firewall Rule**: Implement ONLY from the verified `SpecManifest` and clean-room evidence below. Do not inspect or copy proprietary source code, do not bypass DRM/licensing, never emit `todo!()` stubs, and keep all generated code 100% Rust with zero telemetry.

- **Gate Status**: `PASS`
- **Strict Readiness**: `True`

# Evidence Report: pulseframe

- **Target Domain**: `audio-container`
- **Clean-Room Compliant**: `true`
- **Validation**: valid=`true`, strict_ready=`true`
- **Entries**: 3 total (high: 2, medium: 1, low: 0, unverified: 0)
- **Quarantined Unknowns**: 2
- **Blocking Limitations**: 0

## Evidence Entries

| ID | Confidence | Source Type | Title | Falsification Check | Unknowns |
| :--- | :--- | :--- | :--- | :--- | :--- |
| EV-001 | `high` | `differential_test` | Magic header PFRM, u16 LE version=1, and u16 LE flags bit 1 | Flip byte 0 for InvalidMagic or flip bit 1 at offset 6 and assert is_stereo_96k() | None |
| EV-002 | `high` | `differential_test` | Declared total file length (offset 8) and chunk count (offset 12) | Append 1 byte without updating offset 8 -> SizeMismatch; omit a chunk count -> ChunkCountMismatch | None |
| EV-003 | `medium` | `differential_test` | FourCC + u32 LE TLV chunk table starting at offset 16 | Extend chunk payload length past remaining bytes and assert ChunkOutOfBounds | Flags bits 0 and 2..15 outside bit 1 remain unobserved in minimal exports; Optional trailing CRC32 checksum chunk format in extended files remains unverified |

## Quarantined Unknowns

- Flags bits 0 and 2..15 outside bit 1 remain unobserved in minimal exports
- Optional trailing CRC32 checksum chunk format in extended files remains unverified

## Limitations

| ID | Impact | Description | Mitigation |
| :--- | :--- | :--- | :--- |
| LIM-001 | `degraded` | Extended trailer CRC32 and flags bits outside bit 1 are unverified in minimal exports | Quarantine unknown flag bits verbatim and enforce strict size/chunk-count/bounds validation |

## Target Rust `SpecManifest` Summary

- **Crate**: `pulseframe-rs` (`library_and_cli`)
- **Use Rayon**: `True`
- **Required Evidence IDs**: `EV-001, EV-002, EV-003`
- **Format**: `PulseFrame` (endianness=`little`, has_chunks=`True`)
- **Spec Quarantined Unknowns**:
  - Flags bits 0 and 2..15 outside bit 1 remain unobserved in minimal exports
  - Optional trailing CRC32 checksum chunk format in extended files remains unverified

## Safe Inspection Highlights

- `minimal.inspect.json`: size=76B, sha256=`3c95b2b180f56fd96341bd3b24976f71bb953ceb57018ab9f46d522a75d55d08`, signatures=`custom/unknown`, classification=`structured_binary`, entropy=4.945
- `stereo_96k.inspect.json`: size=104B, sha256=`f0e007dea05d70fa223b7d8a5830ac4f0f22573a01615c5dfe0ec14918b36b40`, signatures=`custom/unknown`, classification=`structured_binary`, entropy=5.4385

## Builder Craft-to-Completion Checklist
1. Preserve clear module boundaries (`error.rs`, `format.rs`, `capabilities.rs`, `lib.rs`).
2. Ensure `cargo check --all-targets` and `cargo test` pass with zero stubs (`todo!()`).
3. Keep telemetry disabled (`ZERO_TELEMETRY == true`) and preserve `QUARANTINED_UNKNOWNS`.

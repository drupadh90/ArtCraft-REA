# ArtCraft-REA Clean-Room Builder Packet

> **Firewall Rule**: Implement ONLY from the verified `SpecManifest` and clean-room evidence below. Do not inspect or copy proprietary source code, do not bypass DRM/licensing, never emit `todo!()` stubs, and keep all generated code 100% Rust with zero telemetry.

- **Gate Status**: `PASS`
- **Strict Readiness**: `True`

# Evidence Report: studio-blend-rs

- **Target Domain**: `blended-clean-room`
- **Clean-Room Compliant**: `true`
- **Validation**: valid=`true`, strict_ready=`true`
- **Entries**: 5 total (high: 3, medium: 2, low: 0, unverified: 0)
- **Quarantined Unknowns**: 3
- **Blocking Limitations**: 0

## Evidence Entries

| ID | Confidence | Source Type | Title | Falsification Check | Unknowns |
| :--- | :--- | :--- | :--- | :--- | :--- |
| EV-T1-001 | `high` | `differential_test` | Magic header PFRM, u16 LE version=1, and u16 LE flags bit 1 | Flip byte 0 for InvalidMagic or flip bit 1 at offset 6 and assert is_stereo_96k() | None |
| EV-T1-002 | `high` | `differential_test` | Declared total file length (offset 8) and chunk count (offset 12) | Append 1 byte without updating offset 8 -> SizeMismatch; omit a chunk count -> ChunkCountMismatch | None |
| EV-T1-003 | `medium` | `differential_test` | FourCC + u32 LE TLV chunk table starting at offset 16 | Extend chunk payload length past remaining bytes and assert ChunkOutOfBounds | Flags bits 0 and 2..15 outside bit 1 remain unobserved in minimal exports; Optional trailing CRC32 checksum chunk format in extended files remains unverified |
| EV-T2-001 | `high` | `public_spec` | Public BPM quantization and cue-marker alignment behavior | Verify cue marker at 24001 frames @ 120 BPM 48kHz snaps to 24000 frames | None |
| EV-T2-002 | `medium` | `black_box_output` | Swing offset quantization rule | With swing=0%, off-beat positions remain strictly equidistant | Triplet swing curve interpolation beyond linear offset remains unverified |

## Quarantined Unknowns

- Flags bits 0 and 2..15 outside bit 1 remain unobserved in minimal exports
- Optional trailing CRC32 checksum chunk format in extended files remains unverified
- Triplet swing curve interpolation beyond linear offset remains unverified

## Limitations

| ID | Impact | Description | Mitigation |
| :--- | :--- | :--- | :--- |
| LIM-T1-001 | `degraded` | Extended trailer CRC32 and flags bits outside bit 1 are unverified in minimal exports | Quarantine unknown flag bits verbatim and enforce strict size/chunk-count/bounds validation |
| LIM-T2-001 | `degraded` | Variable tempo-map ramps within a single project are not yet modeled | Treat single-BPM grid quantization as canonical until tempo-map curves are verified |

## Target Rust `SpecManifest` Summary

- **Crate**: `studio-blend-rs` (`web_app`)
- **Use Rayon**: `True`
- **Required Evidence IDs**: `EV-T1-001, EV-T1-002, EV-T1-003, EV-T2-001, EV-T2-002`
- **Format**: `PulseFrame` (endianness=`little`, has_chunks=`True`)
- **Spec Quarantined Unknowns**:
  - [pulseframe-rs] Flags bits 0 and 2..15 outside bit 1 remain unobserved in minimal exports
  - [pulseframe-rs] Optional trailing CRC32 checksum chunk format in extended files remains unverified
  - [beatgrid-rs] Triplet swing curve interpolation beyond linear offset remains unverified

## Builder Craft-to-Completion Checklist
1. Preserve clear module boundaries (`error.rs`, `format.rs`, `capabilities.rs`, `lib.rs`).
2. Ensure `cargo check --all-targets` and `cargo test` pass with zero stubs (`todo!()`).
3. Keep telemetry disabled (`ZERO_TELEMETRY == true`) and preserve `QUARANTINED_UNKNOWNS`.

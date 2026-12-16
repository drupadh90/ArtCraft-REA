# PulseFrame Clean-Room Example (`examples/pulseframe`)

This directory demonstrates a complete high-rigor **ArtCraft-REA** investigation for a black-box audio container (`.pfrm`):

1. **Scope & Target Contract**: Reconstruct read/write interoperability and batch verification in Rust (`library_and_cli`) using only black-box export fixtures and differential probes (zero proprietary source, zero DRM bypass, zero telemetry).
2. **Differential Analysis & Offset Probing**:
   - `fixtures/minimal.pfrm` vs. `fixtures/minimal_flags_bit1.pfrm` (`packets/diff_flags.json`): 1-parameter diff proving offset `6..8` (`u16` LE `0 -> 2`, bit 1).
   - `fixtures/minimal.pfrm` vs. `fixtures/stereo_96k.pfrm` (`packets/diff.json`, `packets/infer.json`, `packets/scan_chunks.json`): verifies `declared_total_bytes` at offset `8`, `chunk_count` at offset `12`, and FourCC+`u32` LE TLV chunks starting at offset `16`.
3. **Falsifiable Evidence Ledger (`evidence.json`)**: Records `EV-001` (`high`), `EV-002` (`high`), and `EV-003` (`medium`), each with an explicit `falsification_check`, plus quarantined `unknowns` and `LIM-001`.
4. **Clean-Room `SpecManifest` (`spec.json`)**: Declares typed fields, enforced `expected_total_size_field` / `expected_chunk_count_field` invariants, `stereo_96k` flag accessors, and a container `state_machine`.
5. **Craft-to-Completion Rust Crate ([`../pulseframe-rs`](../pulseframe-rs/Cargo.toml))**: Generated via `artcraft_rea craft`, including `src/format.rs`, `src/state_machine.rs`, `src/error.rs`, `src/capabilities.rs`, `src/main.rs`, and `tests/integration_tests.rs`.

## Reproduce With the Python + Rust CLI

```bash
# Run strict validation, regenerate pulseframe-rs, and execute cargo check + cargo test
PYTHONPATH=python-bridge/src python -m artcraft_rea craft \
  --ledger examples/pulseframe/evidence.json \
  --spec examples/pulseframe/spec.json \
  --out examples/pulseframe-rs \
  --force

# Emit Markdown & JSON clean-room handoff packets
PYTHONPATH=python-bridge/src python -m artcraft_rea packet \
  --ledger examples/pulseframe/evidence.json \
  --spec examples/pulseframe/spec.json \
  --format markdown --out examples/pulseframe/agent_packet.md

PYTHONPATH=python-bridge/src python -m artcraft_rea packet \
  --ledger examples/pulseframe/evidence.json \
  --spec examples/pulseframe/spec.json \
  --format json --out examples/pulseframe/agent_packet.json

# Run generated crate CLI directly
cargo run --manifest-path examples/pulseframe-rs/Cargo.toml -- inspect examples/pulseframe/fixtures/stereo_96k.pfrm
```

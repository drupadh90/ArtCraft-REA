# PulseFrame Clean-Room Example (`examples/pulseframe`)

This directory demonstrates a complete **ArtCraft-REA** clean-room reverse-engineering loop for a fictional black-box audio project container (`.pfrm`):

1. **Scope**: Reconstruct read/write interoperability for `.pfrm` containers using only black-box export fixtures and structural observations (no proprietary source code, zero DRM circumvention, zero telemetry).
2. **Observe & Spec Map**: Inspect `fixtures/minimal.pfrm` and `fixtures/stereo_96k.pfrm` with `re-inspect` to record SHA-256 digests, magic prefix (`PFRM`), entropy classification, and ASCII tags.
3. **Byte / Behavior Hypothesis**: Run `re-inspect infer` and `re-inspect diff` across the two fixtures to verify header length fields (`offset 8`) and FourCC+`u32` LE TLV chunks (`offset 16`). Record `EV-001`..`EV-003` and `LIM-001` in `evidence.json`.
4. **Clean-Room Rust Spec**: Freeze `spec.json`, seal `snapshot.json` via `re-evidence snapshot`, and validate cross-references with `re-codegen validate-spec`.
5. **Rust Crate Generation & Verification**: Generate [`../pulseframe-rs`](../pulseframe-rs/Cargo.toml) via `re-codegen generate` (with `rayon` parallel parsing and `thiserror` error handling) and verify with `cargo test`.

## Reproduce With the Python + Rust CLI

```bash
# Validate evidence ledger and cross-referenced clean-room spec
PYTHONPATH=python-bridge/src python -m artcraft_rea validate \
  --ledger examples/pulseframe/evidence.json \
  --spec examples/pulseframe/spec.json \
  --strict

# Regenerate the clean-room Rust crate
PYTHONPATH=python-bridge/src python -m artcraft_rea generate \
  --spec examples/pulseframe/spec.json \
  --ledger examples/pulseframe/evidence.json \
  --out examples/pulseframe-rs \
  --force

# Run the generated crate's unit tests and CLI
cargo test --manifest-path examples/pulseframe-rs/Cargo.toml
cargo run --manifest-path examples/pulseframe-rs/Cargo.toml -- inspect examples/pulseframe/fixtures/stereo_96k.pfrm
```

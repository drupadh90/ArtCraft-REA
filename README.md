<img src="assets/icon.svg" width="64" height="64" alt="">

# ArtCraft-REA

A reusable clean-room reverse-engineering skill and **Python + Rust** toolchain inspired by Brandon Thomas's ArtCraft methodology and Reverse Engineer Anything (REA) workflows.

## Repository Layout

- [`SKILL.md`](SKILL.md) — Skill instructions, clean-room guardrails, 5-step investigation loop, and Evidence Contract.
- [`rust-core/`](rust-core/Cargo.toml) — Rust Cargo workspace:
  - `re-evidence` — Evidence ledger, clean-room compliance checks, limitation tracking, and deterministic SHA-256 snapshots.
  - `re-inspect` — Read-only byte/header inspection, `rayon`-parallel entropy and multi-sample schema inference, byte diffing, and throughput benchmarks.
  - `re-codegen` — Clean-room Rust crate generator (`library`, `cli`, or `library_and_cli`) with `thiserror` errors, optional `rayon` parallelism, unit tests, and zero telemetry.
- [`python-bridge/`](python-bridge/pyproject.toml) — Lightweight Python CLI (`artcraft_rea`) wrapping the Rust binaries, managing steps, formatting agent handoff packets, and running smoke checks.
- [`examples/`](examples/pulseframe/README.md) — End-to-end clean-room `.pfrm` specification, evidence ledger, fixtures, and generated `pulseframe-rs` crate.

## Quick Verification

```bash
# Build & test Rust core workspace
cargo check --manifest-path rust-core/Cargo.toml --all-targets
cargo test --manifest-path rust-core/Cargo.toml

# Run Python orchestrator tests (PowerShell: $env:PYTHONPATH = "python-bridge/src")
PYTHONPATH=python-bridge/src python -m unittest discover -s python-bridge/tests -v

# Run end-to-end smoke check
PYTHONPATH=python-bridge/src python -m artcraft_rea smoke --workdir .artcraft-smoke

# Test the generated example Rust crate
cargo test --manifest-path examples/pulseframe-rs/Cargo.toml
```

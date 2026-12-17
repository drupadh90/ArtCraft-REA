# Contributing to ArtCraft-REA

Thank you for contributing to **ArtCraft-REA**. Because clean-room integrity is central to this skill and toolchain, please follow both the engineering checks and clean-room rules below.

## Clean-Room Contribution Firewall

- **Zero Proprietary Material**: Never submit third-party source code, disassembled output, copied banners/strings, proprietary fonts, shaders, icons, ICC profiles, or copyrighted sample binaries.
- **Observer / Builder Integrity**: Examples and fixtures in this repo MUST use original synthetic artifacts created cleanly for testing and documentation.
- **Original Expression**: Any templates or adapters must emit original names, copy, and zero-telemetry code licensed under `MIT OR Apache-2.0`.

## Development Checks Before Opening a Pull Request

Run all four verification suites cleanly from the repository root:

```bash
cargo check --manifest-path rust-core/Cargo.toml --all-targets
cargo test --manifest-path rust-core/Cargo.toml --workspace
PYTHONPATH=python-bridge/src python -m unittest discover -s python-bridge/tests -v
cargo test --manifest-path examples/pulseframe-rs/Cargo.toml
cargo test --manifest-path examples/studio-blend-rs/Cargo.toml
```

Keep commits small and focused, update `SKILL.md` / `docs/spec.schema.json` whenever CLI flags or `SpecManifest` fields change, and verify that zero `todo!()`/`unimplemented!()` stubs exist.

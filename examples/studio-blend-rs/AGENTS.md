# AGENTS.md — Clean-Room Construction Rules (`studio-blend-rs`)

All AI coding agents and human contributors working inside this repository are bound by this clean-room firewall:

1. **Clean-Room Wall (Absolute)**: Study interoperability requirements ONLY from `SPEC.md`, `SpecManifest` (`spec.json`), published specifications, and external black-box behavior.
   - **NEVER** read, disassemble, decompile (`Ghidra`, `IDA`, `objdump`, etc. on non-permitted proprietary binaries), inspect internal source, or copy target binaries, shaders, fonts, ICC profiles, icons, assets, models, or leaked material.
2. **Observer / Builder Separation**: Implement strictly from `SPEC.md` and verified `evidence.json` IDs. Do not inject unverified offsets, guesses, or proprietary implementation patterns.
3. **Original Expression**:
   - All product names, UI copy, banners, help text, error prose, visual layout, icons, documentation, and internal code architecture MUST be written originally.
   - Functional interoperability constants (format magic tags, chunk IDs, checksum algorithms) are allowed ONLY when justified in clean-room provenance.
4. **Rust-First & Zero Telemetry**: Keep all production logic pure Rust (`cargo test` passing, zero `todo!()` / `unimplemented!()` stubs, `ZERO_TELEMETRY == true`, no hidden network calls or dark patterns).
5. **Oracle Decides**: Never claim feature parity without passing tests. Current maturity: `alpha (0.1.0)`.

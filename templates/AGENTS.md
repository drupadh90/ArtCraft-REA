# AGENTS.md — Clean-Room Construction Rules

Every AI coding agent and human contributor working in this repository MUST follow these Brandon Thomas / ArtCraft-inspired clean-room boundaries:

1. **Clean-Room Wall (Absolute)**:
   - Study interoperability targets strictly from the **outside**: external black-box behavior, public specifications, RFCs, CLI `--help` output, and clean exported artifacts.
   - **NEVER** inspect, disassemble, decompile (`Ghidra`, `IDA`, `Binary Ninja`, `objdump` on proprietary binaries), or copy target source code, binary internals, shaders, fonts, ICC profiles, icons, images, sounds, models, or leaked material.
   - **NEVER** bypass licensing, activation checks, DRM, anti-cheat, anti-tamper, or paywalls.

2. **Observer / Builder Separation**:
   - The **Observer** inspects public specs + black-box diffs and produces `SPEC.md` + `spec.json` (`SpecManifest`) + `evidence.json`.
   - The **Builder** implements **ONLY** from `SPEC.md` and `spec.json`—never reading proprietary binaries, extracted text dumps, or non-public artifacts.
   - When the host supports subagents, use separate Observer and Builder subagents. Otherwise enforce logged phases via `artcraft_rea set-provenance` + `log-phase`.

3. **File-Format Compatibility & Original Expression**:
   - Prioritize exact, lossless round-tripping for public or differentially verified interchange formats. Declare proprietary/undocumented formats out of scope instead of faking support.
   - Rename every user-facing product name, crate/binary name, banner, prompt, help text, error message, config key, and visual design originally. Extracted target strings remain private observation notes only and MUST NEVER appear in shipped code or copy.
   - Any unavoidable interoperability constant (e.g. magic bytes, standard checksum polynomial, sector signature) MUST be justified in `evidence.json` (`add-interop`) and `spec.json`.
   - Shipped `README.md` MUST state: `Unofficial clean-room reimplementation, not affiliated with <Original Product>.`

4. **Rust-First, Native, Local-First & Open**:
   - Ship production engines, format parsers, CLIs, and native UIs in pure Rust with zero telemetry (`ZERO_TELEMETRY == true`), zero Electron/webview wrappers, and `MIT OR Apache-2.0` licensing by default.
   - Never ship `todo!()`, `unimplemented!()`, or stub capabilities. Only claim parity that passes the composite test oracle (`cargo test` + real-sample verification).

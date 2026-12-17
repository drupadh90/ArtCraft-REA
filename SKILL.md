---
name: artcraft-rea
description: >-
  High-rigor clean-room reverse-engineering and Rust re-implementation skill
  combining Reverse Engineer Anything (REA) differential workflows, Craft-Anything
  end-to-end Rust build execution, and Brandon Thomas's ArtCraft clean-room
  methodology. Use when analyzing binary/file formats, protocols, state machines,
  or software behaviors into verified, zero-telemetry 100% Rust crates passing `cargo test`.
---

# ArtCraft-REA: High-Rigor Clean-Room Reverse Engineering & Rust Craft Playbook

ArtCraft-REA enforces **differential, falsifiable reverse engineering** (REA), **clean-room analyst/builder separation** (ArtCraft), and **craft-to-completion Rust delivery** (`rust-core` + generated Rust targets) orchestrated through a thin Python CLI (`python-bridge`).

---

## 1. Trigger Rules

Activate **ArtCraft-REA** when asked to:
- Reverse-engineer or cleanly re-implement a binary format, file container, protocol packet, state machine, export artifact, or software workflow.
- Build a memory-safe, zero-telemetry Rust library, CLI, parser, or standalone alternative from public specs and black-box behavior.
- Perform controlled differential binary/behavior analysis with verifiable evidence and automated `cargo test` proofs.

**Do NOT use this skill to:**
- Decompile, copy, or redistribute proprietary source code.
- Bypass licensing checks, activation servers, DRM, anti-cheat, anti-tamper, or paywalls.
- Ship target parsers, libraries, or applications in non-Rust languages or with uncompiled stubs.

---

## 2. Anti-Hallucination & Anti-Stub Rules (Mandatory)

Never repeat shallow MVP failures:
1. **No Stubs or Placeholders**: Never emit `todo!()`, `unimplemented!()`, empty stub functions, or dummy parsers. Every generated crate MUST compile cleanly (`cargo check --all-targets`) and pass `cargo test`.
2. **No Unproven Magic/Offset Guesses**: Never present a hunch as fact. Every offset, endianness, bitmask, schema field, or state transition used in codegen MUST carry `confidence: "high"` or `"medium"` backed by a `falsification_check` and fixture/doc evidence.
3. **Quarantine Unconfirmed Behavior**: Anything unconfirmed MUST be explicitly quarantined in `unknowns` (at entry/ledger/spec level) and `QUARANTINED_UNKNOWNS` in Rust—never silently omitted or guessed.
4. **Never Stop at Raw Hex**: Raw hex dumps or standalone Python scripts are intermediate analyst outputs, never the deliverable. Finish with compiled, tested Rust code and a clear Proven vs. Unknowns report.
5. **100% Rust Target & Zero Telemetry**: Core tools (`rust-core`) and every generated target crate/app MUST be Rust (`thiserror`/`Result`, optional `rayon`, clear modules, `tests/integration_tests.rs`, `ZERO_TELEMETRY = true`).

---

## 3. Repository Architecture

- [`SKILL.md`](./SKILL.md): Operational playbook, triggers, clean-room rules, differential RE loop, multi-target blending, self-verification, and `localhost` preview gates.
- [`rust-core/`](./rust-core/Cargo.toml): Cargo workspace:
  - [`crates/re-evidence`](./rust-core/crates/re-evidence/Cargo.toml): Evidence ledger (`high|medium|low|unverified`, including `custom_feature`), falsification checks, `unknowns` quarantine, deterministic SHA-256 snapshots, `diff`, and multi-target `merge`.
  - [`crates/re-inspect`](./rust-core/crates/re-inspect/Cargo.toml): Header/magic inspection, bounds-checked typed offset reads (`u8`/`u16`/`u32`/`u64` LE/BE, `cstr`, `lp_u8`/`lp_u16`/`lp_u32`, `bytes:N`), byte/region diffing with LE/BE scalar delta interpretation, `rayon`-parallel wildcard hex/ASCII/TLV chunk scanning, multi-sample schema inference, and `audit-crate` stub detection.
  - [`crates/re-codegen`](./rust-core/crates/re-codegen/Cargo.toml): Generates complete, compilable Rust crates (`Cargo.toml`, `src/error.rs`, `src/format.rs`, `src/state_machine.rs`, `src/capabilities.rs`, `src/custom_features.rs`, `src/server.rs` for `localhost` preview, `src/main.rs`, `tests/integration_tests.rs`) and supports multi-target + custom-feature `blend`.
- [`python-bridge/`](./python-bridge/pyproject.toml): Thin Python CLI (`artcraft_rea`) wrapping `cargo` and Rust tools, running `blend`, `craft --verify-preview`, `preview-verify`, and rendering Markdown/JSON handoff packets.
- [`examples/`](./examples/): End-to-end differential `.pfrm` (`pulseframe-rs`), tempo target (`beatgrid`), and blended `localhost` studio (`studio-blend-rs`).

---

## 4. Differential & Craft-to-Completion Investigation Loop

Execute all five phases in sequence. Do not advance to code generation until Phase 3 gates pass.

### Phase 1 — Scope & Target Contract
1. Define exact target inputs, expected Rust crate output (`library`, `cli`, `library_and_cli`, or `web_app`), public specs allowed, and explicit exclusions (no DRM/licensing/anti-cheat, no proprietary source).
2. Initialize the clean-room project workspace:
   ```bash
   python -m artcraft_rea init --project <name> --domain <domain> --out <work_dir>
   ```

### Phase 2 — Differential Analysis & Safe Offset Probing
Instead of eyeballing raw hex dumps, generate or collect **minimal 1-parameter differential variants** (e.g., two black-box exports changing only one flag, length, or string):
1. Run read-only inspection, offset reads, chunk/pattern scans, and multi-sample inference:
   ```bash
   python -m artcraft_rea inspect --input <sample_a.bin> --out <work_dir>/inspect_a.json
   python -m artcraft_rea diff --left <sample_a.bin> --right <sample_b.bin> --out <work_dir>/diff.json
   python -m artcraft_rea read-offset --input <sample_a.bin> --offset 4 --type u16le
   python -m artcraft_rea scan --input <sample_b.bin> --chunks-from 16 --endian little
   python -m artcraft_rea infer --dir <fixtures_dir> --out <work_dir>/infer.json
   ```
2. Use `diff.json`'s `scalar_candidates` and `regions` to isolate exact changed offsets, length prefixes, flag bits, and delimiters.

### Phase 3 — Falsifiable Hypotheses & Evidence Ledger
1. Record each finding with an `EV-NNN` ID, `source_type`, `source_ref`, `confidence` (`high | medium | low | unverified`), concrete `observations`, an explicit **`falsification_check`** (how the claim can be disproven by mutating bytes/inputs), and any **`unknowns`**:
   ```bash
   python -m artcraft_rea add-evidence \
     --ledger <work_dir>/evidence.json --id EV-001 \
     --title "Magic header and version field" \
     --source-type differential_test \
     --source-ref "diff.json#0..8" \
     --confidence high \
     --obs "Bytes 0..4 = 'PFRM'; bytes 4..6 = u16 LE version=1" \
     --falsification "Flip byte 0 and assert parser returns InvalidMagic" \
     --offset 0 --length 8
   ```
2. Quarantine any unresolved field, flag bit, or opaque payload inside `--unknown` and `add-limitation`.
3. Track hypothesis promotion across revisions with `diff-ledgers` and seal a deterministic snapshot:
   ```bash
   python -m artcraft_rea diff-ledgers --left <old_evidence.json> --right <new_evidence.json>
   python -m artcraft_rea snapshot --ledger <work_dir>/evidence.json --out <work_dir>/snapshot.json
   ```

### Phase 4 — Clean-Room `SpecManifest` (`spec.json`)
Translate ONLY verified (`high` / `medium`) claims into a versioned `SpecManifest`:
- `clean_room`: `clean_room_only`, `no_proprietary_source`, `no_drm_bypass`, `zero_telemetry` (all `true`).
- `format`: `magic_ascii`/`magic_hex`, `endianness`, `header_fields` (`u8|u16|u32|u64|four_cc|bytes|null_string|len_string_u8|len_string_u16|len_string_u32`), `has_chunks`, `expected_total_size_field`, `expected_chunk_count_field`, and `flag_bits`.
- `state_machine` (optional): `initial_state`, `states`, `transitions` citing verified `EV-*` IDs.
- `capabilities`, `custom_features`, and `unknowns`: quarantined unverified edges carried visibly into Rust code.
- `preview` (mandatory for interactive/web/UI builds): `{ host: "127.0.0.1" | "localhost", port: 8787, title, expected_ui_markers }`.
- Validate strictly (`re-codegen` rejects `low` or `unverified` citations in verified fields):
  ```bash
  python -m artcraft_rea validate --ledger <work_dir>/evidence.json --spec <work_dir>/spec.json --strict
  ```

### Phase 4B — Multi-Product Feature Blending & Custom Feature Injection
- **Multi-Product Fusion**: Combine selected verified capabilities from two or more clean-room targets (plus optional custom features) into one unified Rust `SpecManifest` and merged ledger:
  ```bash
  python -m artcraft_rea blend \
    --name <unified-crate> --kind web_app \
    --description "<unified clean-room app>" \
    --source target_a/spec.json:cap_a --ledger target_a/evidence.json \
    --source target_b/spec.json:cap_b --ledger target_b/evidence.json \
    --custom-feature custom_guard:"Add custom validation rule" \
    --preview-port 8787 --preview-marker "Custom Guard" \
    --merged-ledger <work_dir>/merged_evidence.json \
    --out <work_dir>/blended_spec.json
  ```
- **Single-Target + Custom Feature Additions**: Pass a single primary `--source` together with `--custom-feature` or `--custom-features <custom.json>` to extend one target without requiring additional reverse-engineered projects.

### Phase 5 — Autonomous Self-Verification, Self-Repair & Mandatory `localhost` Preview
Never present a target, blended build, or feature-extended build until you have verified it autonomously:
1. Run `craft --verify-preview` (validates gates -> generates Rust modules + `src/server.rs` + `tests/integration_tests.rs` -> runs `audit-crate` for zero `todo!()`/`unimplemented!()` stubs -> runs `cargo check --all-targets` & `cargo test` -> starts and probes `http://localhost:<port>`):
   ```bash
   python -m artcraft_rea craft --ledger <work_dir>/evidence.json --spec <work_dir>/spec.json --out <target_crate_dir> --force --verify-preview
   ```
2. Run standalone `localhost` verification whenever customizing UI/layout, visual markers, or interactive endpoints:
   ```bash
   python -m artcraft_rea preview-verify --crate <target_crate_dir> --port 8787 --marker "<expected UI text>"
   ```
3. **Self-Repair Loop**: If `audit-crate`, `cargo check`, `cargo test`, `GET /` visual/marker checks, `GET /health`, `GET /api/manifest`, or `POST /api/feature/*` / `/api/inspect` / `/api/state/*` fails or shows runtime errors, fix the implementation autonomously and re-run `preview-verify` until green.
4. **Always Report `localhost` Details**: When an interactive/web preview was built, report the exact `http://localhost:<port>` (`http://127.0.0.1:<port>`) URL and start/stop commands:
   - Start: `cargo run --manifest-path <target_crate_dir>/Cargo.toml -- serve --port 8787`
   - Stop: `Ctrl+C`
5. Emit Markdown and JSON handoff reports detailing proven invariants vs. quarantined `unknowns`:
   ```bash
   python -m artcraft_rea packet --ledger <work_dir>/evidence.json --spec <work_dir>/spec.json --format markdown --out <work_dir>/agent_packet.md
   python -m artcraft_rea packet --ledger <work_dir>/evidence.json --spec <work_dir>/spec.json --format json --out <work_dir>/agent_packet.json
   ```

---

## 5. Evidence Contract & Confidence Gate

| Confidence | Allowed in Verified Spec? | Requirement |
| :--- | :--- | :--- |
| `high` (alias `confirmed`) | Yes | Backed by public spec OR controlled round-trip/differential proof + mandatory `falsification_check` |
| `medium` (alias `inferred`) | Yes | Corroborated across >= 2 differential samples or clean structural scan |
| `low` (alias `hypothesis`) | **No** | Single-sample or tentative hypothesis; quarantine open questions in `unknowns` |
| `unverified` | **No** | Opaque or untested behavior; MUST declare non-empty `unknowns` |

---

## 6. Installation & Verification Commands

### Installing From GitHub Into Any Workspace
- Repository: `https://github.com/drupadh90/ArtCraft-REA`
- Archive (`.zip`): `https://github.com/drupadh90/ArtCraft-REA/archive/refs/heads/main.zip`
- Single-line terminal install (into `.agents/skills/artcraft-rea`):
  - macOS / Linux: `curl -fsSL https://raw.githubusercontent.com/drupadh90/ArtCraft-REA/main/install.sh | bash`
  - Windows PowerShell: `irm https://raw.githubusercontent.com/drupadh90/ArtCraft-REA/main/install.ps1 | iex`
  - Once installed, invoke `artcraft-rea <subcommand>` from any working directory (or without pip install, set `PYTHONPATH=<skill_dir>/python-bridge/src` and run `python -m artcraft_rea <subcommand>`).

### Verification Commands (From Skill Root)

```bash
# 1. Build and test the entire Rust workspace
cargo check --manifest-path rust-core/Cargo.toml --all-targets
cargo test --manifest-path rust-core/Cargo.toml --workspace

# 2. Run Python orchestrator unit tests and end-to-end smoke check
PYTHONPATH=python-bridge/src python -m unittest discover -s python-bridge/tests -v
PYTHONPATH=python-bridge/src python -m artcraft_rea smoke --workdir .artcraft-smoke

# 3. Verify the crafted example Rust crates and localhost preview
cargo test --manifest-path examples/pulseframe-rs/Cargo.toml
cargo test --manifest-path examples/studio-blend-rs/Cargo.toml
PYTHONPATH=python-bridge/src python -m artcraft_rea preview-verify --crate examples/studio-blend-rs --port 8787
```

(On Windows PowerShell, set `$env:PYTHONPATH = "python-bridge/src"` before running `python -m ...`.)

---
name: artcraft-rea
description: >-
  Clean-room reverse-engineering and pure-Rust reimplementation skill modeled on
  Brandon Thomas's ArtCraft methodology, combining Reverse Engineer Anything
  (REA) differential black-box analysis with Craft-Anything end-to-end build and
  oracle verification. Use to reconstruct binary/file formats, protocols, state
  machines, or software workflows into verified, zero-telemetry Rust crates.
---

# ArtCraft-REA: Clean-Room Black-Box Reimplementation Playbook

**ArtCraft-REA** enforces a strict **clean-room wall** (no decompilation or asset copying), **Observer / Builder separation**, **file-format compatibility first**, **differential falsifiable evidence**, and **pure-Rust delivery proven by a composite test oracle**.

---

## 1. The Brandon Thomas / ArtCraft Method (Mandatory Principles)

1. **Clean-Room Wall**: Study targets ONLY from outside — observed black-box behavior, public specifications, RFCs, CLI `--help` output, and clean exported files.
   - **NEVER** read, disassemble, decompile (`Ghidra`, `IDA`, `Binary Ninja`, `objdump` on commercial/restricted binaries), or copy target source code, binary internals, shaders, fonts, ICC profiles, icons, images, sounds, models, or leaked material.
   - Ship [`templates/AGENTS.md`](./templates/AGENTS.md) (generated automatically into every crafted crate as `AGENTS.md`) so every coding agent inside the built project remains bound by this clean-room firewall.
2. **Observer / Builder Separation**:
   - The **Observer** studies public specs and black-box behavior and writes `SPEC.md` + `spec.json` (`SpecManifest`) + `evidence.json`.
   - The **Builder** implements **ONLY** from `SPEC.md` and `spec.json` — never reading target binaries, proprietary prose, or uncleaned dumps.
   - Use separate subagents where the host supports them (`separate_agents`), or separated, logged phases (`logged_phases`) recorded in `re-evidence` (`set-provenance` + `log-phase`).
3. **File-Format Compatibility Is the Wedge**: Round-tripping the incumbent's public or differentially proven interchange formats comes first. When a format or subsystem specification is private/unpublished and unproven, declare it **Out of Scope** honestly instead of faking support.
4. **Rust-First, Native, Local-First**: Build core engines, format parsers, CLIs, and UIs in pure Rust (`thiserror`/`anyhow` + `rayon`), native cross-platform + WASM where feasible, zero Electron/webview bloat, zero telemetry (`ZERO_TELEMETRY == true`), and offline-capable.
5. **Test Oracle Decides**: Construct real-sample oracle fixtures (`sample_fixtures`) and golden diff expectations (`oracle.json`) **before** feature coding. Code counts only when the composite oracle passes (`cargo test` + `oracle-verify`), not synthetic self-consistency alone.
6. **Parallel Agents, Independent Subsystems**: When the host offers subagents, split format parser, core engine, CLI/UI/preview, and test oracle across non-overlapping file owners, with a single Integrator merging `src/lib.rs` and running full-crate gates.
7. **Honest Maturity**: Label alpha builds explicitly, state `% workflow coverage` and parity checklists honestly, and publish `QUARANTINED_UNKNOWNS`. Never claim parity the oracle has not proven.
8. **Free / Open by Default**: Ship generated projects under `MIT OR Apache-2.0` (`Cargo.toml` + `README.md`), with no telemetry, lock-in, or dark patterns.

---

## 2. Anti-Hallucination & Anti-Stub Rules

- **No Stubs or Placeholders**: Never leave `todo!()`, `unimplemented!()`, stub panics, or descriptor-only `_descriptor()` wrappers. `audit-crate` fails automatically if any appear.
- **Real-Sample Verification Mandatory**: If `format` models a real file or disk/image format, list real sample files in `SpecManifest.sample_fixtures` so `cargo test` and `oracle-verify` parse every original sample and round-trip cleanly.
- **Experimental vs. Exact Tool Output**: In `re-inspect infer`, `common_prefix_len` and `invariant_offsets` are **exact** across the full shared overlap `0..min_size`. However, `length_hypotheses` and `tlv_hypotheses` are **experimental heuristics** — always confirm or falsify them using `diff` (`scalar_candidates`) and `read-offset`.

---

## 3. Execution Phases (Phase 0 -> Phase 10)

### Phase 0 — Legality & Scope Gate (Must Run First)
1. Check the target's license/Terms of Service and applicable jurisdiction reverse-engineering law (interoperability exemptions vs. explicit prohibitions).
2. Surface any DRM, anti-cheat, anti-tamper, paywall, or contractual restrictions. If the request touches prohibited territory, **stop or narrow scope** to permitted open interoperability formats only.
3. _Honesty boundary_: Clean-room hygiene reduces copyright/trademark risk; it is **not legal advice** or a legal guarantee.

### Phase 1 — Target & Value Contract
1. Identify who is locked in, define the **smallest useful standalone replacement**, and list the exact interchange formats/workflows to round-trip cleanly.
2. Initialize the working project directory:
   ```bash
   python -m artcraft_rea init --project <name> --domain <domain> --out <work_dir>
   ```
3. Customize `templates/AGENTS.md` if needed and plan clean-room provenance.

### Phase 2 — Public-Spec Harvest
1. Gather public RFCs, container/disk specifications, official CLI `--help` documentation, and vendor export schemas.
2. Record `public_spec` citations (`add-evidence --source-type public_spec --source-ref "<doc/url#section>"`).
3. Explicitly list any unpublished or encrypted proprietary subformats in `scope.md` and `unknowns` as **Out of Scope**.

### Phase 3 — Black-Box Observation & Differential Analysis (Observer)
Instead of guessing from raw hex, run controlled **1-parameter differential experiments** (comparing two clean exports differing in one flag, string, count, or entry):
```bash
python -m artcraft_rea inspect --input <sample_a.bin> --min-string 3 --out <work_dir>/inspect_a.json
# Use --min-string 2 when hunting 2-character CLI/command strings (e.g. "ls", "cp"):
python -m artcraft_rea inspect --input <sample_a.bin> --min-string 2 --out <work_dir>/inspect_short.json

python -m artcraft_rea diff --left <sample_a.bin> --right <sample_b.bin> --out <work_dir>/diff.json
python -m artcraft_rea read-offset --input <sample_a.bin> --offset 510 --type u16le
python -m artcraft_rea scan --input <sample_a.bin> --ascii "COMMAND"
python -m artcraft_rea scan --input <sample_a.bin> --pattern "50 46 ?? 4D"
# Note: --pattern parses hex bytes (with ?? wildcards) by default; pass `ascii:<text>` or `--ascii <text>` for ASCII.
python -m artcraft_rea scan --input <sample_b.bin> --chunks-from 16 --endian little
python -m artcraft_rea infer --dir <fixtures_dir> --out <work_dir>/infer.json
```
Log every falsifiable finding (`EV-NNN`), provenance separation, and justified interoperability constants:
```bash
python -m artcraft_rea add-evidence \
  --ledger <work_dir>/evidence.json --id EV-001 \
  --title "Boot jump, offset-3 magic, and 0x55AA signature" \
  --source-type differential_test \
  --source-ref "diff.json#0..16" \
  --confidence high \
  --obs "0..3 = 0xeb3c90; 3..9 = ASCII magic; 510..512 = 0x55aa" \
  --falsification "Flip magic byte at offset 3 and assert parser returns InvalidMagic" \
  --offset 0 --length 16

# Track unknowns/limitations:
cargo run --manifest-path rust-core/Cargo.toml --bin re-evidence -- add-limitation \
  --ledger <work_dir>/evidence.json --id LIM-001 \
  --description "OEM BIOS block semantics unverified" \
  --impact degraded --mitigation "Preserve raw payload bytes cleanly" --evidence EV-001

# Record Observer provenance & log phase:
python -m artcraft_rea set-provenance \
  --ledger <work_dir>/evidence.json --observer observer-agent --mode separate_agents \
  --builder builder-agent --builder-only-spec true
python -m artcraft_rea log-phase \
  --ledger <work_dir>/evidence.json --phase observer --role observer --actor observer-agent \
  --input-ref "fixtures/" --output-ref "SPEC.md" --notes "Black-box diff analysis only; zero decompilation"
```
**Evidence Confidence Gate**:
| Confidence | Allowed in Verified Spec? | Requirement |
| :--- | :--- | :--- |
| `high` (alias `confirmed`) | **Yes** | Backed by public spec OR controlled diff/round-trip + mandatory `--falsification` |
| `medium` (alias `inferred`) | **Yes** | Corroborated across >= 2 differential samples or structural scans |
| `low` (alias `hypothesis`) | **No** | Tentative single-sample guess; keep open questions in `--unknown` |
| `unverified` | **No** | Opaque/untested bytes; MUST declare non-empty `--unknown` |

### Phase 4 — Behavioral `SPEC.md` & `SpecManifest` (Plus Phase 4B Multi-Product Blending)
1. **Observer Handoff**: Observer translates verified (`high` / `medium`) evidence into `<work_dir>/SPEC.md` and `<work_dir>/spec.json` (`SpecManifest`), including real `sample_fixtures`, nested regions/tables, and `transformation` constraints.
2. **Optional Multi-Product Blend or Single-Target Feature Addition (Phase 4B)**:
   ```bash
   python -m artcraft_rea blend \
     --name <unified-crate> --kind web_app \
     --description "<original unified description>" \
     --source target_a/spec.json:cap_a --ledger target_a/evidence.json \
     --source target_b/spec.json:cap_b --ledger target_b/evidence.json \
     --custom-feature guard_rule:"Add domain guard check" \
     --preview-title "<Original Preview Title>" --preview-port 8787 --preview-marker "Guard Rule" \
     --merged-ledger <work_dir>/merged_evidence.json \
     --out <work_dir>/blended_spec.json
   ```
3. Validate strict readiness and seal ledger snapshot before handing off to Builder:
   ```bash
   python -m artcraft_rea snapshot --ledger <work_dir>/evidence.json --out <work_dir>/snapshot.json
   python -m artcraft_rea validate --ledger <work_dir>/evidence.json --spec <work_dir>/spec.json --strict
   python -m artcraft_rea packet --ledger <work_dir>/evidence.json --spec <work_dir>/spec.json --format markdown --out <work_dir>/SPEC.md
   ```

### Phase 5 — Oracle Construction BEFORE Feature Code
Before writing or editing implementation modules, define **concrete verification artifacts**:
1. Add **every observed target file / sample image** to `SpecManifest.sample_fixtures` so generated `integration_oracle_parses_all_real_sample_fixtures` executes automatically in `cargo test`.
2. Create an end-to-end composite `<work_dir>/oracle.json` asserting real CLI outputs and exit codes:
   ```json
   {
     "cases": [
       {
         "command": ["inspect", "fixtures/sample_a.img"],
         "expected_exit_code": 0,
         "expected_stdout_contains": ["Valid document:", "Region kernel", "EntryTable commands"]
       }
     ]
   }
   ```

### Phase 6 — Rust Architecture
Design modular, zero-telemetry crates inside the generated workspace:
- `src/error.rs` (`thiserror` explicit error variants)
- `src/format.rs` (bounds-checked cursor, nested regions, entry/string tables, lossless `encode()`)
- `src/capabilities.rs` (executable `run_<cap>` & `execute_capability` handlers + `QUARANTINED_UNKNOWNS` + `ZERO_TELEMETRY`)
- `src/state_machine.rs`, `src/custom_features.rs`, `src/server.rs` (loopback `localhost` UI/API server)
- `tests/integration_tests.rs` (round-trip + real-sample fixture oracle) and `AGENTS.md`
When subagents are available, assign independent subsystems concurrently with strict non-overlapping file paths and merge through one Integrator.

### Phase 7 — Builder Build & Craft-to-Completion Loop
Log the Builder phase cleanly (`log-phase --phase builder --role builder --actor <builder-id>`), then craft and verify against all real samples and composite oracle:
```bash
python -m artcraft_rea craft \
  --ledger <work_dir>/evidence.json \
  --spec <work_dir>/spec.json \
  --out <target_crate_dir> \
  --force \
  --oracle <work_dir>/oracle.json \
  --verify-preview --html-out <work_dir>/preview.html
```
If any compiler check, unit/integration test, `audit-crate` check (`todo!()`, `unimplemented!()`, or `_descriptor()` stub), or `oracle-verify` check fails, repair in a loop until green.
*(You can also run standalone oracle checks with `python -m artcraft_rea oracle-verify --crate <target_crate_dir> --sample <f1> --oracle <oracle.json>`.)*

### Phase 8 — Clean-Room Transformation & Similarity Audit Gate (Mandatory)
Renaming and recolouring alone are **not sufficient**. Enforce original expression before preview or release:
1. **Rename User-Facing Identity**: Original product name, crate/binary name, distinctive commands (generic `help`/`ls`/`cat` excepted), newly created extensions/magic for native outputs, config keys, and module identifiers.
2. **Rewrite All Text Originally**: Original startup banners, `--help` output, error messages, UI labels, prompts, docs, and comments. Extracted target strings stay in private observation notes only — never shipped.
3. **Redesign Visuals From Scratch**: Custom HTML/UI structure, typography, layout, palette, and original SVG icon (never extracted assets/fonts/sounds/ASCII art).
4. **Original Code & Justified Interop Constants**: No line-by-line translation from decompilers. Any essential interoperability magic/constant (`"55aa"`, FourCC tags, public format signatures) MUST be justified via `add-interop` and listed in `spec.transformation.allowed_interop_constants`.
5. **Non-Affiliation Notice**: Generated `README.md` MUST contain: `"Unofficial clean-room reimplementation, not affiliated with <original>."`.
6. **Run Similarity Audit Gate**:
   ```bash
   python -m artcraft_rea similarity-audit \
     --dir <target_crate_dir> \
     --brand "<OriginalTargetName>" \
     --target-string "<ExtractedBannerOrError>" \
     --allow-interop "<justified_magic>"
   ```
   `craft` also enforces `similarity-audit` automatically whenever `spec.transformation`, `--brand`, or `--target-string` is provided, and FAILS if copied expression or asset hashes remain.

### Phase 9 — Mandatory `localhost` Preview & Standalone Phone HTML
Always verify web/interactive builds autonomously on **`localhost`** (`127.0.0.1` / `localhost`) AND generate the portable single-file HTML inspection snapshot:
```bash
python -m artcraft_rea preview-verify \
  --crate <target_crate_dir> \
  --port 8787 \
  --marker "<expected UI text>" \
  --html-out <work_dir>/preview.html
```
Confirm:
- `GET /health` -> `200 OK`, `zero_telemetry=true`
- `GET /` -> `200 OK`, mobile-responsive UI with **Claimed vs. Observed Verification** and **Known Mistakes/Gaps/Unknowns**
- `GET /api/manifest`, `POST /api/feature/*`, `/api/inspect`, `/api/state/*` pass cleanly with zero panics
- Always report exact `http://localhost:<port>`, `preview.html` path, start command (`cargo run --manifest-path <dir>/Cargo.toml -- serve --port 8787`), and stop command (`Ctrl+C`).

### Phase 10 — Release, Honest Maturity & Maintenance
1. Verify `LICENSE` (`MIT OR Apache-2.0`), `README.md` attribution disclaimer, maturity label (e.g. `alpha (0.1.0)`), workflow coverage `%`, parity checklist, and CI workflow (`cargo check`, `cargo test`).
2. Keep optional extras separate from the core open reimplementation, triage real-sample edge cases incrementally, and never inflate claimed parity beyond passing oracle coverage.

---

## 4. Complete `SpecManifest` Field Reference (`docs/spec.schema.json`)

Print the machine-readable Draft 2020-12 JSON Schema anytime via:
```bash
python -m artcraft_rea schema --out spec.schema.json
```

### Top-Level `SpecManifest` Fields
| Field | Type | Required | Description |
| :--- | :--- | :--- | :--- |
| `spec_version` | `string` (`"1.0"`) | Yes | Spec schema version (`"1.0"`). |
| `crate_name` | `string` | Yes | Lowercase Cargo crate name (`[a-z][a-z0-9_-]*`, no target brand names). |
| `crate_kind` | enum | Yes | One of `"library"`, `"cli"`, `"library_and_cli"`, `"web_app"`. |
| `description` | `string` | Yes | Original non-empty crate description. |
| `evidence_ledger_sha256` | `string \| null` | No | Optional SHA-256 snapshot digest sealing `evidence.json`. |
| `required_evidence_ids` | `string[]` | Cond. | Required unless `custom_features` is non-empty; every cited `EV-*` must be `high`/`medium` in ledger. |
| `clean_room` | object | Yes | `{ clean_room_only: true, no_proprietary_source: true, no_drm_bypass: true, zero_telemetry: true }`. |
| `use_rayon` | `bool` | No | Enables `rayon` batch parallelism (`parse_many_parallel`), default `false`. |
| `blend_sources` | `BlendSourceSpec[]` | No | Provenance metadata emitted by `blend`. |
| `format` | `FormatSpec \| null` | No | Binary/container/disk format specification. |
| `state_machine` | `StateMachineSpec \| null` | No | `{ initial_state, states: string[], transitions: [{ from_state, event, to_state, evidence_id }] }`. |
| `capabilities` | `CapabilitySpec[]` | No | `[{ id, name, description, source_target?, evidence_ids, inputs?, outputs?, unknowns? }]`. |
| `custom_features` | `CustomFeatureSpec[]` | No | `[{ id, name, description, route_path?, ui_label?, handler_summary?, inputs?, outputs?, acceptance_checks? }]`. |
| `preview` | `LocalhostPreviewSpec \| null` | No | `{ host: "127.0.0.1" \| "localhost", port (>= 1024), title, ui_theme?, expected_ui_markers[] }`. |
| `sample_fixtures` | `string[]` | No | Real fixture paths (resolved from CWD, `spec.json` dir, or crate dir) verified in `cargo test` oracle. |
| `transformation` | `TransformationSpec \| null` | No | Clean-room rewrite rules & similarity audit configuration. |
| `unknowns` | `string[]` | No | Quarantined unverified fields/bits (`unresolved_unknowns` accepted as alias). |

### `FormatSpec` & Nested Offset Structures
| Field | Type | Required | Description |
| :--- | :--- | :--- | :--- |
| `format_name` | `string` | Yes | Human format name. |
| `magic_ascii` / `magic_hex` | `string \| null` | No | Primary magic signature bytes (if both set, must match). |
| `magic_offset` | `usize` | No | Byte offset of primary magic (default `0`, e.g. `3` after 3-byte jump). |
| `header_offset` | `usize \| null` | No | Byte offset where sequential `header_fields` start (default `magic_offset + magic.len()`). |
| `endianness` | enum | Yes | `"little"` or `"big"`. |
| `header_fields` | `FieldSpec[]` | No | Sequential or explicit-`offset` fields (`kind`: `u8`, `u16`, `u32`, `u64`, `four_cc`, `bytes` [`byte_len`], `null_string`, `len_string_u8`, `len_string_u16`, `len_string_u32`; optional `offset`, `endianness`, `expected_const`). |
| `has_chunks` | `bool` | No | Parses FourCC+`u32` TLV chunk stream after header. |
| `expected_total_size_field` | `string \| null` | No | Integer header field validated against `data.len()`. |
| `expected_chunk_count_field` | `string \| null` | No | Integer header field validated against chunk count (`has_chunks=true`). |
| `flag_bits` | `FlagBitSpec[]` | No | `[{ name, field_name, bit (<64), description, evidence_id }]`. |
| `signature_checks` | `SignatureCheckSpec[]` | No | Extra fixed-offset signatures (`[{ name, offset, magic_ascii?, magic_hex?, evidence_id }]`, e.g. `0x55aa` @ `510`). |
| `nested_regions` | `NestedRegionSpec[]` | No | Offset-addressed sub-headers (`[{ name, offset?, offset_field?, size?, size_field?, magic_ascii?, magic_hex?, fields: FieldSpec[], description, evidence_id }]`). |
| `entry_tables` | `EntryTableSpec[]` | No | Structured tables (`[{ name, offset?, offset_field?, entry_count?, count_field?, entry_size?, terminator_byte?, string_table_ref?, fields: FieldSpec[], description, evidence_id }]`). |
| `string_tables` | `StringTableSpec[]` | No | Null-terminated string pools (`[{ name, offset?, offset_field?, size?, size_field?, max_entries?, description, evidence_id }]`). |

### `TransformationSpec`
`{ original_target_name, clean_room_product_name, excluded_target_brands[], forbidden_target_strings[], forbidden_asset_sha256[], allowed_interop_constants[], maturity_label?, workflow_coverage_pct? (0..=100) }`

### Worked Nested-Format Example (Boot Sector -> Kernel -> Command Table -> String Pool)
```json
{
  "spec_version": "1.0",
  "crate_name": "cleanboot-img",
  "crate_kind": "library_and_cli",
  "description": "Clean-room nested OS image inspector and packager",
  "required_evidence_ids": ["EV-001", "EV-002"],
  "clean_room": { "clean_room_only": true, "no_proprietary_source": true, "no_drm_bypass": true, "zero_telemetry": true },
  "format": {
    "format_name": "CleanBootDisk",
    "magic_ascii": "CLEANX",
    "magic_offset": 3,
    "header_offset": 9,
    "endianness": "little",
    "header_fields": [
      { "name": "boot_jmp", "kind": "bytes", "offset": 0, "byte_len": 3, "description": "x86 short jump", "evidence_id": "EV-001" },
      { "name": "kernel_off", "kind": "u32", "description": "Kernel offset", "evidence_id": "EV-001" },
      { "name": "cmd_off", "kind": "u32", "description": "Command table offset", "evidence_id": "EV-002" },
      { "name": "cmd_count", "kind": "u16", "description": "Command entries", "evidence_id": "EV-002" },
      { "name": "str_off", "kind": "u32", "description": "String pool offset", "evidence_id": "EV-002" },
      { "name": "str_size", "kind": "u32", "description": "String pool size", "evidence_id": "EV-002" }
    ],
    "signature_checks": [
      { "name": "mbr_sig", "offset": 510, "magic_hex": "55aa", "evidence_id": "EV-001" }
    ],
    "nested_regions": [
      {
        "name": "kernel", "offset_field": "kernel_off", "size": 64, "magic_ascii": "KRNL",
        "fields": [{ "name": "entry_point", "kind": "u32", "description": "Entry address", "evidence_id": "EV-001" }],
        "description": "Kernel header at offset from boot block", "evidence_id": "EV-001"
      }
    ],
    "string_tables": [
      { "name": "names", "offset_field": "str_off", "size_field": "str_size", "description": "String pool", "evidence_id": "EV-002" }
    ],
    "entry_tables": [
      {
        "name": "commands", "offset_field": "cmd_off", "count_field": "cmd_count", "entry_size": 16, "terminator_byte": 0,
        "fields": [
          { "name": "name", "kind": "null_string", "offset": 0, "description": "Command name", "evidence_id": "EV-002" },
          { "name": "opcode", "kind": "u32", "offset": 12, "description": "Command opcode", "evidence_id": "EV-002" }
        ],
        "description": "Shell command dispatch table", "evidence_id": "EV-002"
      }
    ]
  },
  "capabilities": [
    { "id": "CAP-001", "name": "parse_image", "description": "Decode boot block, kernel region, commands, and strings", "evidence_ids": ["EV-001", "EV-002"] }
  ],
  "sample_fixtures": ["fixtures/sample_a.img", "fixtures/sample_b.img"],
  "transformation": {
    "original_target_name": "TargetOS",
    "clean_room_product_name": "CleanBoot",
    "excluded_target_brands": ["TargetOS"],
    "forbidden_target_strings": ["TargetOS Copyright"],
    "allowed_interop_constants": ["55aa", "KRNL"],
    "maturity_label": "alpha (0.1.0)",
    "workflow_coverage_pct": 80
  }
}
```

---

## 5. Multi-Agent Adapters & Graceful Degradation

- **Subagent-Capable Hosts (Claude Code, Codex CLI, Antigravity)**:
  - Use [`adapters/claude-code/SKILL.md`](./adapters/claude-code/SKILL.md) or [`adapters/antigravity/SKILL.md`](./adapters/antigravity/SKILL.md).
  - Run separate Observer and Builder subagents (`--mode separate_agents`) + optional parallel subsystem builders (`format`, `engine`, `ui`, `tests`) merged by one Integrator.
- **Single-Agent Hosts (Cursor Rules, generic `AGENTS.md` / CLI)**:
  - Use [`adapters/cursor/artcraft-rea.mdc`](./adapters/cursor/artcraft-rea.mdc) or root `SKILL.md` + `templates/AGENTS.md`.
  - Enforce `--mode logged_phases` via `set-provenance` + `log-phase`; write `SPEC.md` + `spec.json` before starting implementation, never reusing extracted target prose.
- **Environments Without Rust (`cargo` / `rustc` missing)**:
  - Do NOT pretend Rust compilation succeeded. Run available inspection/evidence scripts (`python -m artcraft_rea inspect/diff/add-evidence`), prepare `SPEC.md` / `spec.json`, and state explicitly in the handoff report that `cargo check`, `cargo test`, `oracle-verify`, and `preview-verify` remain unverified until executed with Rust installed.

---

## 6. Verification Commands (Skill Root)

```bash
cargo check --manifest-path rust-core/Cargo.toml --all-targets
cargo test --manifest-path rust-core/Cargo.toml --workspace
PYTHONPATH=python-bridge/src python -m unittest discover -s python-bridge/tests -v
PYTHONPATH=python-bridge/src python -m artcraft_rea smoke --workdir .artcraft-smoke
cargo test --manifest-path examples/pulseframe-rs/Cargo.toml
cargo test --manifest-path examples/studio-blend-rs/Cargo.toml
PYTHONPATH=python-bridge/src python -m artcraft_rea preview-verify --crate examples/studio-blend-rs --port 8787
```
*(Windows PowerShell: set `$env:PYTHONPATH = "python-bridge/src"` before `python -m artcraft_rea ...`.)*

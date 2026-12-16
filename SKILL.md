---
name: artcraft-rea
description: >-
  Clean-room reverse-engineering and Rust re-implementation skill inspired by
  Brandon Thomas's ArtCraft methodology and Reverse Engineer Anything (REA)
  workflows. Use when reconstructing software capabilities, binary/file formats,
  protocols, or CLI/application workflows from public specs and black-box
  observations into verified, memory-safe, zero-telemetry 100% Rust crates.
---

# ArtCraft-REA: Clean-Room Reverse Engineering & Rust Re-Implementation

ArtCraft-REA combines **clean-room engineering** (strict analyst/builder separation driven by verifiable evidence) with a **Rust-first execution engine** (`rust-core`) and a lightweight **Python orchestrator** (`python-bridge`).

---

## 1. Trigger Rules

Activate **ArtCraft-REA** when the user asks to:
- Reverse-engineer or cleanly re-implement a file format, binary header, protocol packet, export artifact, or software capability.
- Build a clean-room Rust alternative or interoperability tool for an existing application, format, or workflow.
- Audit, diff, infer schemas from, or document unknown/under-documented binary or structured artifacts with verifiable evidence trails.

**Do NOT use this skill to:**
- Decompile, copy, or redistribute proprietary source code.
- Bypass licensing checks, activation servers, DRM, anti-tamper, paywalls, or access controls.
- Build target applications in languages other than Rust when Rust re-implementation is requested.

---

## 2. Clean-Room & Rust-First Guardrails

Every session executing ArtCraft-REA MUST enforce these invariants:

1. **Strict Clean-Room Sourcing**: Reconstruct capabilities only from publicly documented specifications, black-box inputs/outputs, exported files, and safe structural/byte observations. Never ingest or mirror proprietary source code.
2. **No DRM / Licensing Bypass**: Refuse any task involving keygens, license/entitlement circumvention, DRM stripping, or credential bypass.
3. **Analyst / Builder Firewall**:
   - **Analyst phase** (`re-inspect` + `re-evidence`): inspects black-box artifacts and public docs, recording factual observations in `evidence.json` and functional requirements in `spec.json`.
   - **Builder phase** (`re-codegen` + Rust implementation): reads ONLY the sanitized `spec.json` and functional `evidence.json` contract to implement clean-room Rust crates from scratch.
4. **Evidence Traceability**: Every structural claim, magic byte, field offset, or behavioral rule must map to an `Evidence ID` (`EV-NNN`), explicit `source_ref`, `confidence` level, and `unresolved_unknowns`.
5. **100% Rust Target Mandate**: Every generated library, CLI, analyzer, or application MUST be written in Rust (`cargo` workspace/crate) with clear module boundaries, idiomatic `Result` / `thiserror` error handling, unit tests, optional `rayon` data-parallelism, and **zero telemetry**.

---

## 3. Repository Architecture

- [`SKILL.md`](./SKILL.md): Methodology, guardrails, investigation loop, and evidence contract.
- [`rust-core/`](./rust-core/Cargo.toml): Cargo workspace containing:
  - [`re-evidence`](./rust-core/crates/re-evidence/Cargo.toml): Evidence ledger, clean-room guard validation, deterministic SHA-256 snapshots, and limitation tracking.
  - [`re-inspect`](./rust-core/crates/re-inspect/Cargo.toml): Safe read-only byte/header inspection, `rayon`-parallel entropy & multi-sample schema inference, byte diffing, and throughput benchmarks.
  - [`re-codegen`](./rust-core/crates/re-codegen/Cargo.toml): Validated clean-room Rust crate generator (`lib`, `cli`, or `lib+cli`) with round-trip tests and zero telemetry.
- [`python-bridge/`](./python-bridge/pyproject.toml): Lightweight Python package (`artcraft_rea`) that wraps the Rust binaries, manages investigation state, formats evidence packets for coding agents, and runs smoke checks.
- [`examples/`](./examples/): End-to-end clean-room specification, evidence ledger, sample fixtures, and generated Rust crate (`pulseframe-rs`).

---

## 4. Step-by-Step Investigation Loop

Execute the workflow sequentially. Do not jump to code generation before completing the evidence and specification gates.

### Step 1 — Scope
1. Define the target capability, binary/file format, or workflow boundary in plain functional terms.
2. List permitted public references (RFCs, public format docs, official CLI `--help`, observable exports) and explicitly declare out-of-scope items (e.g., DRM, undocumented telemetry, proprietary codecs).
3. Initialize the evidence ledger:
   ```bash
   python -m artcraft_rea init --project <name> --domain <domain> --out <work_dir>
   ```

### Step 2 — Observe & Spec Map
1. Collect representative black-box fixture files (valid minimal samples, variations differing in a single parameter, edge-case inputs) and record their SHA-256 hashes.
2. Run safe read-only inspection via the Python bridge (which delegates to Rust `re-inspect`):
   ```bash
   python -m artcraft_rea inspect --input <fixture.bin> --out <packet.json>
   ```
3. Map each public spec clause or observable fixture property into `evidence.json` using `re-evidence add` with `source_type`, `source_ref`, and initial `confidence`.

### Step 3 — Byte / Behavior Hypothesis
1. Generate differential fixtures (e.g., vary one field or input flag at a time) and run parallel Rust inference and diffing:
   ```bash
   python -m artcraft_rea infer --inputs <sample1.bin> <sample2.bin> --out <schema_hint.json>
   python -m artcraft_rea diff --left <sample1.bin> --right <sample2.bin>
   ```
2. Record concrete hypotheses (magic bytes, endianness, header offsets, FourCC/TLV chunks, state transitions) as `EV-*` entries.
3. Promote hypotheses to `confirmed` ONLY when corroborated by either public documentation or controlled black-box round-trip/differential tests.
4. Log every unverified field, opaque payload, or ambiguity in `unresolved_unknowns` and `limitations`. Never hallucinate certainty for opaque bytes.

### Step 4 — Clean-Room Rust Spec
1. Author a clean-room `spec.json` describing:
   - Target `crate_name`, `crate_kind` (`library`, `cli`, or `library_and_cli`), `use_rayon` flag.
   - Clean-room attestation (`clean_room_only`, `no_proprietary_source`, `no_drm_bypass`, `zero_telemetry` — all `true`).
   - Verified `format` layout (magic bytes, endianness, header fields with `evidence_id`, optional chunk/TLV container rules) and `capabilities`.
   - Any remaining `unresolved_unknowns`.
2. Validate both the evidence ledger and cross-referenced spec before code generation:
   ```bash
   python -m artcraft_rea validate --ledger <evidence.json> --spec <spec.json>
   python -m artcraft_rea snapshot --ledger <evidence.json> --out <snapshot.json>
   ```

### Step 5 — Rust Crate Generation & Verification
1. Scaffold the 100% Rust crate from the verified specification:
   ```bash
   python -m artcraft_rea generate --spec <spec.json> --ledger <evidence.json> --out <target_crate_dir>
   ```
2. Implement any custom domain algorithms inside the generated crate's Rust modules (`src/format.rs`, `src/capabilities.rs`, `src/error.rs`), preserving clean module boundaries and zero telemetry.
3. Add golden-fixture unit tests, malformed-input tests, and round-trip encode/decode assertions.
4. Verify the entire build and produce an agent packet / report:
   ```bash
   cargo test --manifest-path <target_crate_dir>/Cargo.toml
   python -m artcraft_rea packet --ledger <evidence.json> --spec <spec.json> --out <agent_packet.md>
   ```

---

## 5. Evidence Contract

Every `evidence.json` ledger MUST validate against `re-evidence`:

| Field | Type | Requirement |
| :--- | :--- | :--- |
| `schema_version` | string | Must be `"1.0"` |
| `project_name` | string | Non-empty identifier |
| `target_domain` | string | Functional domain (e.g., `"binary-container"`, `"audio-export"`) |
| `clean_room` | object | `{ clean_room_only, prohibited_sources_excluded, no_drm_bypass, telemetry_disabled }` (all `true`) |
| `entries` | array | List of `EvidenceEntry` records |
| `limitations` | array | List of `LimitationEntry` records (`LIM-NNN`) |

### `EvidenceEntry` Fields
- `evidence_id`: Unique ID matching `EV-[A-Za-z0-9_-]+` (e.g., `EV-001`).
- `title`: Short factual claim.
- `source_type`: One of `public_spec`, `black_box_output`, `binary_fixture`, `protocol_capture`, `differential_test`.
- `source_ref`: Verifiable citation (RFC/spec section, file path + byte range, or test command).
- `confidence`: One of `confirmed`, `inferred`, `hypothesis`, `unverified`.
- `observations`: Non-empty list of observed facts.
- `unresolved_unknowns`: List of open questions or opaque byte ranges (may be empty if fully confirmed).
- `fixture_sha256`: Optional 64-char lowercase hex SHA-256 of the source artifact.
- `byte_range`: Optional `{ "offset": u64, "length": u64 }`.

### Confidence Promotion Rule
- `unverified` -> `hypothesis`: Observed in >= 1 sample or inferred via `re-inspect`.
- `hypothesis` -> `inferred`: Corroborated across >= 2 differential samples via `re-inspect infer` / `diff`.
- `inferred` -> `confirmed`: Independently verified against a public specification OR confirmed via black-box round-trip/reference decoder output.

---

## 6. Installation & Verification Commands

### Installing From GitHub Into Any Workspace
- Repository: `https://github.com/drupadh90/ArtCraft-REA`
- Archive (`.zip`): `https://github.com/drupadh90/ArtCraft-REA/archive/refs/heads/main.zip`
- Quick install into a project skill directory (`.agents/skills/artcraft-rea`):
  ```bash
  git clone https://github.com/drupadh90/ArtCraft-REA.git .agents/skills/artcraft-rea
  cargo build --manifest-path .agents/skills/artcraft-rea/rust-core/Cargo.toml --bins
  python3 -m pip install -e .agents/skills/artcraft-rea/python-bridge
  ```
  Once installed via `pip install -e`, invoke `artcraft-rea <subcommand>` from any working directory (or without installing, set `PYTHONPATH=<skill_dir>/python-bridge/src` and run `python -m artcraft_rea <subcommand>`).

### Verification Commands (From Skill Root)

Run these commands from the repository root to verify `rust-core`, `python-bridge`, and `examples`:

```bash
# 1. Build and test the Rust core workspace
cargo check --manifest-path rust-core/Cargo.toml
cargo test --manifest-path rust-core/Cargo.toml

# 2. Run Python bridge unit tests and end-to-end smoke check
PYTHONPATH=python-bridge/src python -m unittest discover -s python-bridge/tests -v
PYTHONPATH=python-bridge/src python -m artcraft_rea smoke --workdir .artcraft-smoke

# 3. Verify the generated example Rust crate
cargo test --manifest-path examples/pulseframe-rs/Cargo.toml
```

(On Windows PowerShell, set `$env:PYTHONPATH = "python-bridge/src"` before invoking `python -m ...`.)

<img src="assets/icon.svg" width="64" height="64" alt="ArtCraft-REA clean-room emblem">

# ArtCraft-REA

[![CI](https://github.com/drupadh90/ArtCraft-REA/actions/workflows/ci.yml/badge.svg)](https://github.com/drupadh90/ArtCraft-REA/actions/workflows/ci.yml)
[![License: Apache-2.0](https://img.shields.io/badge/License-Apache_2.0-blue.svg)](LICENSE)
[![Maturity: Alpha 0.2.0](https://img.shields.io/badge/Maturity-Alpha_0.2.0-amber.svg)](#honest-maturity--limitations)

A clean-room reverse-engineering skill and **Rust-first + Python-orchestrated** toolchain for AI coding agents (**Codex CLI**, **Claude Code**, **Cursor**, **Antigravity**, and generic `AGENTS.md`/`SKILL.md` agents).

> **Methodological Inspiration**: ArtCraft-REA is inspired by **Brandon Thomas** and the **ArtCraft** clean-room reimplementation approach (external black-box study, strict clean-room walls, observer/builder separation, interchange format compatibility first, native pure-Rust implementations, composite test oracles, and honest alpha maturity). This project is an independent open-source skill and implies no endorsement by or affiliation with Brandon Thomas or ArtCraft.

---

## Safe Installation (Clone & Inspect First)

Review scripts before executing them in your workspace:

```bash
# 1. Clone and inspect locally (Recommended)
git clone --depth 1 https://github.com/drupadh90/ArtCraft-REA.git .agents/skills/artcraft-rea
less .agents/skills/artcraft-rea/install.sh   # Windows: Get-Content .agents/skills/artcraft-rea/install.ps1

# 2. Run local offline installer for your workspace (macOS/Linux)
bash .agents/skills/artcraft-rea/install.sh --local-repo .agents/skills/artcraft-rea

# 2b. Windows PowerShell (local offline install)
powershell -ExecutionPolicy Bypass -File .agents\skills\artcraft-rea\install.ps1 -LocalRepo .agents\skills\artcraft-rea
```

<details>
<summary>Convenience 1-line network installers (with TLS 1.2+, retries/backoff, and archive fallback)</summary>

> Review [`install.sh`](install.sh) or [`install.ps1`](install.ps1) first before piping from the network.

- **macOS / Linux:**
  ```bash
  curl -fsSL --retry 3 https://raw.githubusercontent.com/drupadh90/ArtCraft-REA/main/install.sh | bash
  ```
- **Windows PowerShell:**
  ```powershell
  irm https://raw.githubusercontent.com/drupadh90/ArtCraft-REA/main/install.ps1 | iex
  ```
- **Offline / Custom Path (`ARTCRAFT_SKILL_DIR` / `ARTCRAFT_LOCAL_REPO`):** Set `ARTCRAFT_SKILL_DIR` to relocate the skill directory, or `ARTCRAFT_LOCAL_REPO=/path/to/ArtCraft-REA` to install strictly offline.

</details>

---

## Multi-Agent Compatibility & 1-Line Setup

Paste this universal instruction into **Codex CLI**, **Claude Code**, **Cursor**, or **Antigravity**:

```text
Clone https://github.com/drupadh90/ArtCraft-REA into .agents/skills/artcraft-rea, build rust-core, copy templates/AGENTS.md if needed, and follow .agents/skills/artcraft-rea/SKILL.md across Phases 0-10.
```

| Coding Agent | Exact Install Command | Host Adapter / Rule | Quick Paste Prompt |
| :--- | :--- | :--- | :--- |
| **Codex CLI** | `bash install.sh --agent codex --with-agents-md` | `.agents/skills/artcraft-rea/SKILL.md` + [`templates/AGENTS.md`](templates/AGENTS.md) | `Read .agents/skills/artcraft-rea/SKILL.md and AGENTS.md; run Phases 0-10 using python -m artcraft_rea.` |
| **Claude Code** | `bash install.sh --agent claude-code --with-agents-md` | [`.claude/skills/artcraft-rea` (`adapters/claude-code/SKILL.md`)](adapters/claude-code/SKILL.md) | `Use .claude/skills/artcraft-rea with separate Observer/Builder subagents per adapters/claude-code/SKILL.md.` |
| **Cursor** | `bash install.sh --agent cursor --with-agents-md` | [`.cursor/rules/artcraft-rea.mdc` (`adapters/cursor/artcraft-rea.mdc`)](adapters/cursor/artcraft-rea.mdc) | `Apply @artcraft-rea rules: log phases via artcraft_rea set-provenance and verify oracle before preview.` |
| **Antigravity** | `powershell -ExecutionPolicy Bypass -File install.ps1 -Agent antigravity -WithAgentsMd` | [`adapters/antigravity/SKILL.md`](adapters/antigravity/SKILL.md) | `Follow .agents/skills/artcraft-rea/SKILL.md with Observer/Builder separation and craft --verify-preview.` |
| **Generic `AGENTS.md`** | `git clone --depth 1 https://github.com/drupadh90/ArtCraft-REA.git .agents/skills/artcraft-rea` | [`SKILL.md`](SKILL.md) + [`templates/AGENTS.md`](templates/AGENTS.md) | `Follow .agents/skills/artcraft-rea/SKILL.md; record logged_phases provenance and keep zero telemetry.` |

> **Graceful Degradation**:
> - **No subagents on host?** Use `--mode logged_phases` + `log-phase` in `re-evidence` so one agent cleanly isolates observation from implementation.
> - **No Rust (`cargo`/`rustc`) installed?** Install still succeeds for inspection/evidence scripts (`python -m artcraft_rea inspect/diff/add-evidence`); explicitly report that Rust compilation, oracle execution, and `localhost` preview remain unverified on that host.

---

## Direct Download Links

| Resource | Direct URL |
| :--- | :--- |
| **GitHub Repository** | https://github.com/drupadh90/ArtCraft-REA |
| **Source Archive (`.zip`)** | https://github.com/drupadh90/ArtCraft-REA/archive/refs/heads/main.zip |
| **Source Archive (`.tar.gz`)** | https://github.com/drupadh90/ArtCraft-REA/archive/refs/heads/main.tar.gz |
| **Playbook (`SKILL.md`)** | https://raw.githubusercontent.com/drupadh90/ArtCraft-REA/main/SKILL.md |
| **Clean-Room Spec JSON Schema** | [`docs/spec.schema.json`](docs/spec.schema.json) |

---

## Repository Layout

- [`SKILL.md`](SKILL.md) — Clean-room methodology (Brandon Thomas / ArtCraft Phases 0–10), Clean-Room Transformation & Similarity Audit gates, complete `SpecManifest` reference, and worked nested-format example.
- [`templates/AGENTS.md`](templates/AGENTS.md) — Clean-room firewall template auto-installed into every crafted project.
- [`adapters/`](adapters/claude-code/SKILL.md) — Host adapters for Claude Code, Cursor (`.mdc`), and Antigravity.
- [`install.sh`](install.sh) / [`install.ps1`](install.ps1) — Resilient multi-agent installers with TLS 1.2+, exponential backoff retries, archive fallback, and offline `ARTCRAFT_LOCAL_REPO` mode.
- [`rust-core/`](rust-core/Cargo.toml) — Pure-Rust workspace:
  - `crates/re-evidence` — Falsifiable evidence ledger, `unknowns` quarantine, deterministic SHA-256 snapshots, `diff`, `merge`, and observer/builder provenance (`set-provenance`, `log-phase`, `add-interop`).
  - `crates/re-inspect` — Safe inspection (`--min-string 3` default), offset reads (`read-offset`), full-overlap `infer` (`common_prefix_len` & `invariant_offsets`), `diff` (`scalar_candidates`), MBR `0x55AA`/TAR/media signature detection, `rayon` pattern/TLV scanning, `audit-crate` stub + `_descriptor` check, and `similarity-audit` clean-room trademark/string/asset-hash scanner.
  - `crates/re-codegen` — Compilable Rust crate generator (`SpecManifest` with `magic_offset`, fixed-offset signature checks, `nested_regions`, `entry_tables`, `string_tables`, executable `capabilities`, `state_machine.rs`, `custom_features.rs`, `server.rs`, `AGENTS.md`, real-sample `sample_fixtures` oracle tests, `schema` Draft 2020-12 export, and `blend`).
- [`python-bridge/`](python-bridge/pyproject.toml) — Thin Python CLI (`artcraft_rea`) wrapping `cargo` + Rust tools with `craft`, `oracle-verify`, `similarity-audit`, `preview-verify --html-out`, Markdown/JSON builder packets, and smoke verification.
- [`examples/`](examples/pulseframe/README.md) — Differential container crate (`pulseframe-rs`), tempo target (`beatgrid`), and blended `localhost` studio crate ([`studio-blend-rs`](examples/studio-blend/README.md)).

---

## Quick Verification

```bash
# 1. Check and test rust-core workspace
cargo check --manifest-path rust-core/Cargo.toml --all-targets
cargo test --manifest-path rust-core/Cargo.toml --workspace

# 2. Run Python orchestrator tests (PowerShell: $env:PYTHONPATH = "python-bridge/src")
PYTHONPATH=python-bridge/src python -m unittest discover -s python-bridge/tests -v

# 3. End-to-end smoke check + crafted examples + localhost preview
PYTHONPATH=python-bridge/src python -m artcraft_rea smoke --workdir .artcraft-smoke
cargo test --manifest-path examples/pulseframe-rs/Cargo.toml
cargo test --manifest-path examples/studio-blend-rs/Cargo.toml
PYTHONPATH=python-bridge/src python -m artcraft_rea preview-verify --crate examples/studio-blend-rs --port 8787
```

---

## Honest Maturity & Limitations

- **Current Stage**: `alpha (0.2.0)` — tested across Rust unit/integration suites, Python CLI bridge, real-sample `.pfrm` oracle parsing, synthetic nested OS image parsing, clean-room similarity auditing, and `localhost` + mobile HTML preview verification.
- **Exact vs. Experimental**: `re-inspect infer` computes exact `common_prefix_len` and `invariant_offsets` across the full `0..min_size` overlap, while `length_hypotheses` and `tlv_hypotheses` remain **experimental heuristics** that require `diff` + `read-offset` verification.
- **Format Boundaries**: Proprietary, encrypted, obfuscated, or undisclosed formats that cannot be cleanly reconstructed from public specs or black-box diffs are intentionally declared **Out of Scope**.
- **Legal Disclaimer**: Technical clean-room tooling and similarity checks reduce infringement/trademark risk; they do **not** constitute legal advice or guarantee compliance under your target's license terms or jurisdiction.

<img src="assets/icon.svg" width="64" height="64" alt="">

# ArtCraft-REA

A high-rigor clean-room reverse-engineering skill and **Rust-first + Python-orchestrated** toolchain combining **Reverse Engineer Anything (REA)** differential workflows, **Craft-Anything** end-to-end Rust build verification, and Brandon Thomas's **ArtCraft** clean-room methodology.

## Paste Into Any Coding Agent (1-Line Auto-Download & Use)

Paste this single line into **Antigravity**, **Claude Code**, **Codex**, or **Cursor** inside any project:

```text
Download and install ArtCraft-REA from https://github.com/drupadh90/ArtCraft-REA into .agents/skills/artcraft-rea (using install.sh / install.ps1 or git clone --depth 1), build rust-core, and follow .agents/skills/artcraft-rea/SKILL.md for this project.
```

## Single-Line Terminal Download

- **macOS / Linux (1-line download + build + install):**
  ```bash
  curl -fsSL https://raw.githubusercontent.com/drupadh90/ArtCraft-REA/main/install.sh | bash
  ```
- **Windows PowerShell (1-line download + build + install):**
  ```powershell
  irm https://raw.githubusercontent.com/drupadh90/ArtCraft-REA/main/install.ps1 | iex
  ```
- **Git Clone Only (all platforms):**
  ```bash
  git clone --depth 1 https://github.com/drupadh90/ArtCraft-REA.git .agents/skills/artcraft-rea
  ```

### Install Into Another Agent Path (Optional)

Set `ARTCRAFT_SKILL_DIR` before running `install.sh` / `install.ps1` (defaults to `.agents/skills/artcraft-rea`):

| Coding Agent | Project-Local Path (Default) | Global User Path (`ARTCRAFT_SKILL_DIR`) |
| :--- | :--- | :--- |
| **Antigravity** | `.agents/skills/artcraft-rea` | `~/.gemini/config/skills/artcraft-rea` |
| **Codex CLI** | `.agents/skills/artcraft-rea` | `~/.codex/skills/artcraft-rea` |
| **Claude Code** | `.claude/skills/artcraft-rea` | `~/.claude/skills/artcraft-rea` |
| **Cursor / Generic** | `.agents/skills/artcraft-rea` | `~/.agents/skills/artcraft-rea` |

## Direct Download Links

| Resource | Direct URL |
| :--- | :--- |
| **GitHub Repository** | https://github.com/drupadh90/ArtCraft-REA |
| **Download Archive (`.zip`)** | https://github.com/drupadh90/ArtCraft-REA/archive/refs/heads/main.zip |
| **Download Archive (`.tar.gz`)** | https://github.com/drupadh90/ArtCraft-REA/archive/refs/heads/main.tar.gz |
| **Raw Skill File (`SKILL.md`)** | https://raw.githubusercontent.com/drupadh90/ArtCraft-REA/main/SKILL.md |

> **Prerequisites**: Rust (`cargo` / `rustc`) and Python `3.10+`. Without `pip install -e`, invoke the CLI from any project directory via `PYTHONPATH=.agents/skills/artcraft-rea/python-bridge/src python -m artcraft_rea --help`.

---

## Repository Layout

- [`SKILL.md`](SKILL.md) — High-rigor playbook: anti-stub/anti-hallucination rules, clean-room boundaries, differential RE loop, falsification contract, and craft-to-completion gates.
- [`install.sh`](install.sh) / [`install.ps1`](install.ps1) — Single-line installers that download the repo, build `rust-core`, and register `artcraft-rea`.
- [`rust-core/`](rust-core/Cargo.toml) — Rust Cargo workspace:
  - `crates/re-evidence` — Evidence ledger (`high|medium|low|unverified`, including `custom_feature`), falsification checks, `unknowns` quarantine, deterministic SHA-256 snapshots, `diff`, and multi-target `merge`.
  - `crates/re-inspect` — Safe header/magic inspection, typed offset reads (`u8`/`u16`/`u32`/`u64` LE/BE, `cstr`, `lp_u8`/`lp_u16`/`lp_u32`), byte/region diffing with scalar-delta decoding, `rayon` wildcard hex/ASCII/TLV scanning, multi-sample schema inference, and `audit-crate` stub verification.
  - `crates/re-codegen` — Compilable Rust crate generator from verified `SpecManifest` files (typed headers, bounds-checked readers, `thiserror` errors, bitflag accessors, optional `state_machine.rs`, `custom_features.rs`, `server.rs` `localhost` preview server, `rayon` batch parsing, `tests/integration_tests.rs`, plus multi-target + custom-feature `blend`).
- [`python-bridge/`](python-bridge/pyproject.toml) — Lightweight Python CLI (`artcraft_rea`) wrapping `cargo` and Rust tools, running `blend`, `craft --verify-preview`, `preview-verify`, rendering Markdown/JSON handoff reports, and executing smoke checks.
- [`examples/`](examples/pulseframe/README.md) — Differential `.pfrm` crate (`pulseframe-rs`), second target (`beatgrid`), and blended `localhost` studio crate ([`studio-blend-rs`](examples/studio-blend/README.md)) passing `cargo test` and `localhost` HTTP verification.

## Quick Verification

```bash
# Build & test Rust core workspace
cargo check --manifest-path rust-core/Cargo.toml --all-targets
cargo test --manifest-path rust-core/Cargo.toml --workspace

# Run Python orchestrator tests (PowerShell: $env:PYTHONPATH = "python-bridge/src")
PYTHONPATH=python-bridge/src python -m unittest discover -s python-bridge/tests -v

# Run end-to-end smoke check
PYTHONPATH=python-bridge/src python -m artcraft_rea smoke --workdir .artcraft-smoke

# Test the crafted example Rust crates and localhost preview
cargo test --manifest-path examples/pulseframe-rs/Cargo.toml
cargo test --manifest-path examples/studio-blend-rs/Cargo.toml
PYTHONPATH=python-bridge/src python -m artcraft_rea preview-verify --crate examples/studio-blend-rs --port 8787
```

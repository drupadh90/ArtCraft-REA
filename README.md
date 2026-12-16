<img src="assets/icon.svg" width="64" height="64" alt="">

# ArtCraft-REA

A reusable clean-room reverse-engineering skill and **Python + Rust** toolchain inspired by Brandon Thomas's ArtCraft methodology and Reverse Engineer Anything (REA) workflows.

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

- [`SKILL.md`](SKILL.md) — Skill instructions, clean-room guardrails, 5-step investigation loop, and Evidence Contract.
- [`install.sh`](install.sh) / [`install.ps1`](install.ps1) — Single-line installers that download the repo, build `rust-core`, and register `artcraft-rea`.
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

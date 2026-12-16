<img src="assets/icon.svg" width="64" height="64" alt="">

# ArtCraft-REA

A reusable clean-room reverse-engineering skill and **Python + Rust** toolchain inspired by Brandon Thomas's ArtCraft methodology and Reverse Engineer Anything (REA) workflows.

## Direct Download Links

| Resource | Direct URL |
| :--- | :--- |
| **GitHub Repository** | https://github.com/drupadh90/ArtCraft-REA |
| **Download Repository (`.zip`)** | https://github.com/drupadh90/ArtCraft-REA/archive/refs/heads/main.zip |
| **Download Repository (`.tar.gz`)** | https://github.com/drupadh90/ArtCraft-REA/archive/refs/heads/main.tar.gz |
| **Raw Skill File (`SKILL.md`)** | https://raw.githubusercontent.com/drupadh90/ArtCraft-REA/main/SKILL.md |

---

## Install Into Your Coding Agent

Coding agents discover skills from project-local or global skill folders. Install the **entire repository** (not just `SKILL.md` alone) so the agent has `rust-core/`, `python-bridge/`, and `examples/` alongside `SKILL.md`.

### Skill Install Paths by Coding Agent

| Coding Agent | Project-Local Path (Recommended) | Global User Path |
| :--- | :--- | :--- |
| **Antigravity** | `.agents/skills/artcraft-rea` | `~/.gemini/config/skills/artcraft-rea` |
| **Codex CLI** | `.agents/skills/artcraft-rea` | `~/.codex/skills/artcraft-rea` |
| **Claude Code** | `.claude/skills/artcraft-rea` | `~/.claude/skills/artcraft-rea` |
| **Cursor / Generic** | `.agents/skills/artcraft-rea` | `~/.agents/skills/artcraft-rea` |

> **Prerequisites**: Rust (`cargo` / `rustc`) and Python `3.10+`.

### Option 1: Install via `git clone`

**macOS / Linux (`bash` / `zsh`):**
```bash
git clone https://github.com/drupadh90/ArtCraft-REA.git .agents/skills/artcraft-rea
cargo build --manifest-path .agents/skills/artcraft-rea/rust-core/Cargo.toml --bins
python3 -m pip install -e .agents/skills/artcraft-rea/python-bridge
```

**Windows (PowerShell):**
```powershell
git clone https://github.com/drupadh90/ArtCraft-REA.git .agents/skills/artcraft-rea
cargo build --manifest-path .agents/skills/artcraft-rea/rust-core/Cargo.toml --bins
python -m pip install -e .agents/skills/artcraft-rea/python-bridge
```

*(For global installation, replace `.agents/skills/artcraft-rea` with e.g. `~/.claude/skills/artcraft-rea`, `~/.codex/skills/artcraft-rea`, or `~/.gemini/config/skills/artcraft-rea`.)*

### Option 2: Direct Download Without `git` (`curl` / PowerShell)

**macOS / Linux (`curl` + `tar`):**
```bash
mkdir -p .agents/skills/artcraft-rea
curl -fsSL https://github.com/drupadh90/ArtCraft-REA/archive/refs/heads/main.tar.gz \
  | tar -xz --strip-components=1 -C .agents/skills/artcraft-rea
cargo build --manifest-path .agents/skills/artcraft-rea/rust-core/Cargo.toml --bins
python3 -m pip install -e .agents/skills/artcraft-rea/python-bridge
```

**Windows (PowerShell `Invoke-WebRequest` + `Expand-Archive`):**
```powershell
New-Item -ItemType Directory -Force -Path .agents/skills | Out-Null
Invoke-WebRequest -Uri "https://github.com/drupadh90/ArtCraft-REA/archive/refs/heads/main.zip" -OutFile "$env:TEMP\ArtCraft-REA.zip"
Expand-Archive -Path "$env:TEMP\ArtCraft-REA.zip" -DestinationPath "$env:TEMP\ArtCraft-REA-extract" -Force
Move-Item "$env:TEMP\ArtCraft-REA-extract\ArtCraft-REA-main" ".agents/skills/artcraft-rea" -Force
Remove-Item "$env:TEMP\ArtCraft-REA.zip", "$env:TEMP\ArtCraft-REA-extract" -Recurse -Force
cargo build --manifest-path .agents/skills/artcraft-rea/rust-core/Cargo.toml --bins
python -m pip install -e .agents/skills/artcraft-rea/python-bridge
```

### Option 3: Give This Download Command/Prompt to a Coding Agent

Paste this directly to your coding agent so it downloads, compiles, and verifies ArtCraft-REA automatically:

> Download and install the ArtCraft-REA skill from `https://github.com/drupadh90/ArtCraft-REA` (or `https://github.com/drupadh90/ArtCraft-REA/archive/refs/heads/main.zip`) into `.agents/skills/artcraft-rea`, build `rust-core/Cargo.toml`, install `python-bridge` (`pip install -e .agents/skills/artcraft-rea/python-bridge`), read `.agents/skills/artcraft-rea/SKILL.md`, and verify with `artcraft-rea smoke --workdir .artcraft-smoke`.

If you prefer not to run `pip install -e`, invoke the CLI from any project directory via `PYTHONPATH`:

```bash
PYTHONPATH=.agents/skills/artcraft-rea/python-bridge/src python3 -m artcraft_rea --help
```

---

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

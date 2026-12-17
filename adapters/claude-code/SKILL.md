---
name: artcraft-rea
description: >-
  Clean-room reverse engineering and pure-Rust reimplementation playbook modeled
  on Brandon Thomas's ArtCraft methodology. Use for file-format/protocol
  reconstruction, differential analysis, clean-room specs, and tested Rust
  crates with Observer/Builder separation.
---

# ArtCraft-REA Adapter for Claude Code

Load and follow the full specification and CLI workflow in [`../../SKILL.md`](../../SKILL.md) (or installed `~/.claude/skills/artcraft-rea/SKILL.md`).

## Claude Code Orchestration Rules

1. **Observer / Builder Separation via Subagents**:
   - Spawn an **Observer** subagent (read-only analysis + black-box `artcraft_rea inspect/diff/scan/infer` + `re-evidence` + writing `SPEC.md` & `spec.json`).
   - Spawn a separate **Builder** subagent giving it **ONLY** `SPEC.md`, verified `spec.json`, and `templates/AGENTS.md`—never raw proprietary target binaries or extracted banner/string dumps.
   - Record separation cleanly:
     ```bash
     python -m artcraft_rea set-provenance --ledger <work>/evidence.json --observer claude-observer --builder claude-builder --mode separate_agents --builder-only-spec true
     ```
2. **Parallel Subsystem Fan-Out (Phase 6–7)**:
   - Assign independent subsystems (`format.rs`, `engine`, `ui`/`server.rs`, `tests/`) to parallel worker subagents with non-overlapping file ownership, and keep one Integrator responsible for `src/lib.rs`, `cargo test`, `audit-crate`, `similarity-audit`, `oracle-verify`, and `preview-verify`.
3. **Host Degradation**: If running in single-agent mode without subagents, switch to `--mode logged_phases` with explicit `log-phase` records before coding. If `cargo` is unavailable, run `inspect`/`diff`/`evidence`/`validate` via Python and clearly state that Rust compilation/oracle checks were not executed on this host.

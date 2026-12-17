---
name: artcraft-rea
description: >-
  High-rigor clean-room reverse engineering and pure-Rust reimplementation skill
  modeled on Brandon Thomas's ArtCraft methodology.
---

# ArtCraft-REA Adapter for Antigravity

Invoke `<skill_dir>/SKILL.md` (default `.agents/skills/artcraft-rea/SKILL.md`) for clean-room format/software reimplementation.

## Antigravity Subagent & Verification Guidance

- **Observer / Builder Firewall**: Use Antigravity `invoke_subagent` with separate Observer (`research` or isolated phase) and Builder (`self`) subagents when delegating multi-step clean-room reconstructions. Pass ONLY `SPEC.md`, `spec.json`, and `templates/AGENTS.md` to the Builder.
- **Provenance**: Record `set-provenance --mode separate_agents` (or `--mode logged_phases` when single-agent) and `log-phase`.
- **Composite Oracle & Localhost Preview**: Run `python -m artcraft_rea craft --force --verify-preview --html-out <preview.html>` and confirm all real fixtures pass `cargo test` + `oracle-verify` + `similarity-audit`. Report the `http://localhost:<port>` URL, start/stop commands, and honest maturity/coverage gaps.

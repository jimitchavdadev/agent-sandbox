# AGENTS.md — `agent-sandbox`

## Resume Protocol
When opening this repository in a new session:
1. Read `STATE.md` and `PLAN.md` immediately to resume from the exact checkpoint.
2. Check `git status` and `git branch -a`.

## Rules
- **Branching**: Never commit directly to `main`. Implement phases on a feature branch (e.g. `feat/implementation-phases`), verify all tests, and merge into `main`.
- **Self-Contained Isolation**: Everything for this project lives strictly inside this directory. Never reference sibling project folders or shared parent files.
- **Size Cap**: Keep total directory size strictly under **1 GB** (`du -sh .`).
- **Verification**: Always run real Linux isolation tests (`cargo test`) and never claim kernel isolation features work without empirically testing them on the host kernel.

## Installed Local Skills (`.agents/skills/`)
- `rust-best-practices`
- `kernel-security`
- `linux-kernel-architecture`
- `parse-dont-validate`
- `e2e-testing-patterns`
- `technical-writing`

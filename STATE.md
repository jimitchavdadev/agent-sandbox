# Project State — `agent-sandbox`

- **Status**: Phase 1 Complete (Scaffold, docs, skills on `main`; ready to branch for Phase 2–4)
- **Active Branch**: `main`
- **Last Verified Command**: `npx skills add` audit checks passed
- **Folder Size Cap**: < 1 GB (currently < 1 MB)

## Where We Left Off
Project scaffold, documentation, and local skills (`rust-best-practices`, `kernel-security`, `linux-kernel-architecture`, `parse-dont-validate`) are in place. Next step is branching from `main` to implement the Rust namespace + cgroup/rlimit + seccomp-bpf sandbox runner and run real Linux isolation tests.

## Resume Checklist
1. Read `PLAN.md` and check current git branch (`git status && git branch -a`).
2. Run `cargo test` to verify current test status.
3. Inspect `.agents/skills/` for domain guidance before editing.

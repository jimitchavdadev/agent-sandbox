# Project State — `agent-sandbox`

- **Status**: Phases 1–4 Complete, verified on Linux kernel 7.3.7, and merged to `main`
- **Active Branch**: `main` (merged from `feat/implementation-phases`)
- **Last Verified Commands**:
  - `cargo test`: 5/5 passed (`test_basic_execution_and_fs_isolation`, `test_hard_timeout_kills_process`, `test_network_and_seccomp_isolation`, `test_memory_cap_enforced`, `test_output_cap_truncation`)
  - `./target/release/agent-sandbox run --json --timeout-ms 1000 --memory-mb 128 -- /bin/sh -c 'echo ok'`: exited 0 in `14 ms`, `cgroup_applied: true` (`memory.max=128M, pids.max=32, cpu.max=100%`)
- **Folder Size Cap**: < 1 GB (currently `38M` including `target/`)

## Where We Left Off
Full Linux namespace + `pivot_root` + cgroups v2 + `rlimit` + raw `seccomp-bpf` + `SIGKILL` watchdog sandbox runner is implemented, tested, and merged to `main`.

## Resume Checklist & Next Ideas
1. Run `cargo test` to verify all 5 isolation tests pass on the host kernel.
2. Next ideas: add read-only `/etc/resolv.conf` + optional HTTP proxy sidecar for `--allow-net` allowlisting, or Landlock LSM path restrictions as an extra defense-in-depth layer.

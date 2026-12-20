# agent-sandbox

`agent-sandbox` is a Linux process sandbox written in Rust for running untrusted, model-generated commands without a container daemon. It isolates child processes using kernel namespaces, `pivot_root`, cgroups v2, resource limits, a raw `seccomp-bpf` filter, and a hard wall-clock `SIGKILL` watchdog.

Read [ARCHITECTURE.md](ARCHITECTURE.md) for the process topology, mount isolation sequence, BPF filter layout, and kernel trade-offs.

## Purpose and scope

Running LLM-generated shell or Python snippets directly on a developer workstation exposes host files, local credentials, and outbound network sockets to arbitrary code. Full VM or Docker stacks add daemon overhead or fail inside environments where privileged daemons cannot run.

`agent-sandbox` uses unprivileged Linux user namespaces so a single binary can confine untrusted execution in roughly `14 ms` of startup overhead. It targets modern Linux kernels (`x86_64` or `aarch64`) with unprivileged user namespaces enabled (`kernel.unprivileged_userns_clone=1`) and optional systemd user-slice cgroup v2 delegation.

## Build and quickstart

Requirements: Linux kernel with unprivileged user namespaces, Rust toolchain (`cargo`), and `libc` crate (`0.2`).

```bash
cargo build --release
./target/release/agent-sandbox run --json --workdir /tmp/work --timeout-ms 2000 --memory-mb 128 --pids 32 -- /bin/sh -c 'ls -la /work'
```

## CLI reference

| Flag | Default | Description |
|---|---|---|
| `--workdir` | current directory | Host path bind-mounted read-write at `/work` inside the sandbox |
| `--timeout-ms` | `5000` | Wall-clock deadline before `SIGKILL` is sent to the process group |
| `--memory-mb` | `256` | Address-space (`RLIMIT_AS`) and cgroup `memory.max` cap in MiB |
| `--pids` | `32` | Cgroup `pids.max` cap (also bounds `RLIMIT_NPROC` safely) |
| `--cpu-pct` | `100` | Cgroup v2 `cpu.max` quota percentage over a `100 ms` period |
| `--max-output-bytes` | `262144` | Maximum captured stdout and stderr bytes per stream |
| `--allow-net` | off | Keep host network namespace and allow `AF_INET`/`AF_INET6` sockets |
| `--no-seccomp` | off | Skip installing the `seccomp-bpf` filter |
| `--no-pivot-root` | off | Run inside `--workdir` without constructing an isolated rootfs |
| `--json` | off | Emit structured JSON execution report to stdout |

Exit behavior: passes through the child exit code, returns `124` on wall-clock timeout, and returns `128 + signal` when killed by a signal.

## Verification

Run the integration and CLI end-to-end suite:

```bash
cargo test
```

All 6 tests run against real Linux kernel enforcement on the host:

- `test_basic_execution_and_fs_isolation`: confirms `/work` read-write access and verifies host `/home` is invisible inside the sandboxed root.
- `test_hard_timeout_kills_process`: executes `sleep 30` under a `200 ms` deadline and verifies `SIGKILL` termination under `2 s`.
- `test_network_and_seccomp_isolation`: runs Python `socket(AF_INET, SOCK_STREAM)` and verifies `PermissionError` (`EPERM`) from `seccomp-bpf` alongside `CLONE_NEWNET`.
- `test_memory_cap_enforced`: attempts a `200 MB` allocation under `--memory-mb 96` and confirms containment.
- `test_output_cap_truncation`: truncates high-volume stdout at `512` bytes and sets `stdout_truncated: true`.
- `test_cli_json_and_timeout_exit_code`: verifies JSON output fields and exit code `124` via the compiled binary.

Measured release invocation (`--timeout-ms 1000 --memory-mb 128 -- /bin/sh -c 'echo ok'`) completed in `14 ms` with `cgroup_applied: true` (`memory.max=128M, pids.max=32, cpu.max=100%`).

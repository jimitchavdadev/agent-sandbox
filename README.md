# agent-sandbox

A lightweight, OS-level **sandboxed code runner for AI agents** written in **Rust** using direct Linux kernel primitives — zero Docker daemon, zero container runtime bloat.

## Why Rust?
- **Single-threaded pre-exec control**: Unlike Go (whose runtime spawns OS threads before `main()`, breaking `unshare(CLONE_NEWUSER)` with `EINVAL`), Rust lets us execute `unshare` / `clone` / UID-GID mapping / `pivot_root` / `seccomp-bpf` deterministically before spawning untrusted code.
- **Direct `libc` & BPF filter control**: Builds raw `sock_fprog` seccomp-bpf filters with `PR_SET_NO_NEW_PRIVS` and `SECCOMP_MODE_FILTER` with zero C wrapper dependencies.
- **Tiny static/release footprint**: Binary is a few MB; stays way below the 1GB folder cap.

## Isolation Layers
1. **Linux Namespaces**: `CLONE_NEWUSER`, `CLONE_NEWPID`, `CLONE_NEWNS` (mount), `CLONE_NEWNET` (no external network), `CLONE_NEWIPC`, `CLONE_NEWUTS` via `unshare` + child PID 1 fork.
2. **Filesystem Root Isolation**: Private `tmpfs` / minimal read-only bind mounts (`/usr`, `/lib`, `/lib64`, `/bin`, `/etc/ld.so.cache` if present) + writable bounded `/work` + `pivot_root` (or `chroot` fallback when restricted) so host files outside the workspace are invisible.
3. **cgroups v2 + `rlimit` Resource Caps**: `memory.max`, `pids.max`, `cpu.max` when cgroup v2 delegation is available, paired with `RLIMIT_AS`, `RLIMIT_CPU`, `RLIMIT_FSIZE`, `RLIMIT_NOFILE`, `RLIMIT_NPROC` kernel enforcement.
4. **seccomp-bpf Syscall Filter**: Blocks dangerous syscalls (`ptrace`, `mount`, `umount2`, `kexec_load`, `init_module`, `finit_module`, `bpf`, `perf_event_open`, `reboot`, `swapon`, `swapoff`, `keyctl`, `add_key`, `userfaultfd`, `io_uring_setup`, `clone3` namespace escapes, raw `socket` for `AF_INET`/`AF_INET6`/`AF_PACKET`/`AF_NETLINK`) returning `EPERM`.
5. **Hard Timeouts & Output Caps**: Monotonic wall-clock watchdog sending `SIGKILL` to the sandboxed process group + bounded stdout/stderr ring/byte caps.

## Quickstart
```bash
cargo build --release
cargo test
./target/release/agent-sandbox run --timeout-ms 2000 --memory-mb 128 -- /bin/sh -c 'echo hello from sandbox'
```

## Git Workflow
- Never commit directly to `main`.
- Implement phases on a feature branch, verify tests, then merge into `main`.

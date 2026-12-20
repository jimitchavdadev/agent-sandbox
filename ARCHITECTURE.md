# System architecture

`agent-sandbox` coordinates a three-process lifecycle (`parent -> supervisor -> target`) so cgroup enrollment, namespace creation, filesystem pivoting, and timeout killing happen in strict kernel order without multithreaded `unshare` hazards.

## Process and isolation lifecycle

```
parent (agent-sandbox)
  |-- creates stdout/stderr/sync pipes (O_CLOEXEC)
  |-- forks supervisor
  |-- attaches supervisor PID to cgroup v2 leaf (memory.max, pids.max, cpu.max)
  |-- writes 1-byte ack on sync pipe
  |-- polls waitpid(WNOHANG) against monotonic deadline; sends SIGKILL to -pgid on timeout
  v
supervisor (single-threaded)
  |-- setsid/setpgid(0, 0)
  |-- reads sync ack
  |-- unshare(CLONE_NEWUSER | CLONE_NEWPID | CLONE_NEWNS | CLONE_NEWIPC | CLONE_NEWUTS [| CLONE_NEWNET])
  |-- writes /proc/self/setgroups="deny", uid_map, gid_map
  |-- forks target (becomes PID 1 in the new PID namespace)
  |-- waits for target and exits with target status
  v
target (PID 1 in sandbox)
  |-- dups stdout/stderr pipes
  |-- setup_isolated_rootfs(): private mount propagation, tmpfs root, RO binds (/bin,/usr,/lib,/lib64), RW /work, /dev/{null,zero,urandom}, fresh /proc, pivot_root + umount2(MNT_DETACH)
  |-- apply_rlimits(): RLIMIT_AS, RLIMIT_CPU, RLIMIT_FSIZE, RLIMIT_NOFILE, RLIMIT_CORE=0
  |-- apply_seccomp(): PR_SET_NO_NEW_PRIVS + raw sock_fprog filter
  |-- execvp(command)
```

Because Linux rejects `unshare(CLONE_NEWPID)` from taking effect on the calling process itself and rejects `unshare(CLONE_NEWUSER)` in multithreaded processes, Rust's single-threaded `fork()` before `std::thread::spawn` allows `supervisor` to unshare user and PID namespaces cleanly while `target` enters as PID 1. Killing PID 1 on timeout tears down any descendants inside the PID namespace.

## Code architecture

| File | Responsibility | Key symbols |
|---|---|---|
| `src/config.rs` | Validated runner parameters and result payload | `SandboxConfig`, `ExecutionResult` |
| `src/cli.rs` | Flag parsing and help text | `parse_cli`, `CliOptions` |
| `src/runner.rs` | Pipes, fork tree, watchdog loop, bounded stream reads | `run_sandboxed` |
| `src/namespace.rs` | User/PID/mount/net/IPC/UTS unshare, bind mounts, `pivot_root` | `enter_user_and_namespaces`, `setup_isolated_rootfs` |
| `src/cgroup.rs` | Delegated cgroup v2 leaf lifecycle and RAII cleanup | `attach_cgroup`, `CgroupGuard` |
| `src/rlimit.rs` | Process resource caps prior to `execvp` | `apply_rlimits` |
| `src/seccomp.rs` | Raw BPF bytecode assembler and `prctl` installation | `apply_seccomp` |
| `src/report.rs` | Zero-dependency JSON escaping and formatting | `to_json` |
| `src/main.rs` | Exit code propagation (`124` on timeout) | `main` |

## seccomp-bpf policy

`src/seccomp.rs` builds a raw `sock_fprog` filter executed in the kernel on every syscall:

1. Loads `seccomp_data.arch` (offset `4`) and kills the process (`SECCOMP_RET_KILL_PROCESS`) if it does not match the compile-time architecture (`AUDIT_ARCH_X86_64` or `AUDIT_ARCH_AARCH64`).
2. Loads `seccomp_data.nr` (offset `0`) and returns `EPERM` (`SECCOMP_RET_ERRNO | EPERM`) for 22 high-risk syscalls: `ptrace`, `mount`, `umount2`, `kexec_load`, `kexec_file_load`, `init_module`, `finit_module`, `delete_module`, `bpf`, `perf_event_open`, `reboot`, `swapon`, `swapoff`, `add_key`, `keyctl`, `request_key`, `userfaultfd`, `io_uring_setup`, `personality`, `unshare`, `setns`, and `pivot_root`.
3. When `--allow-net` is false, inspects `SYS_socket` (`seccomp_data.args[0]` at offset `16`) and returns `EPERM` for `AF_INET`, `AF_INET6`, `AF_PACKET`, and `AF_NETLINK` while permitting `AF_UNIX` so local pipes and libc internals keep working.

## Design choices and known limits

- **Dual cgroups v2 and `rlimit` enforcement**: `src/cgroup.rs` probes `/sys/fs/cgroup/user.slice/user-<uid>.slice/user@<uid>.service/agent-sandbox-pool` and `/proc/self/cgroup` for writable cgroup v2 controllers. When delegated controllers are absent (for example inside nested containers), `attach_cgroup` records the reason in `cgroup_note` and relies on `setrlimit` caps.
- **Denylist BPF over strict allowlist**: Blocking dangerous kernel-surface syscalls plus non-local sockets lets unmodified interpreters (Python, `/bin/sh`, `gcc`) run without maintaining per-runtime syscall profiles, at the cost of a wider syscall surface than a minimal static-binary allowlist.
- **Read-only host toolchain binds**: The isolated rootfs bind-mounts `/bin`, `/usr`, `/lib`, and `/lib64` read-only so interpreters work without copying container images. Host-specific libraries inside those directories remain readable inside the sandbox, while `/home`, host `/tmp`, and `/etc` outside those paths are excluded after `pivot_root`.

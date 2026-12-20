# Implementation Plan — `agent-sandbox`

## Phase 1: Scaffold, Docs & Skills
- [x] Initialize standalone git repo and GitHub remote
- [x] Install project-local skills from `skills.sh`
- [x] Write `README.md`, `PLAN.md`, `STATE.md`, `AGENTS.md`

## Phase 2: Core CLI, Config & Namespace Isolation
- [x] Typed CLI/runner configuration (`src/config.rs`, `src/cli.rs`, `src/report.rs`)
- [x] `unshare(CLONE_NEWUSER | CLONE_NEWPID | CLONE_NEWNS | CLONE_NEWNET | CLONE_NEWIPC | CLONE_NEWUTS)` + `uid_map` / `gid_map` / `setgroups=deny`
- [x] Inner PID 1 fork + private `tmpfs` + read-only system bind mounts + `pivot_root` + `/proc` mount

## Phase 3: Resource Caps, Timeouts & seccomp-bpf
- [x] cgroups v2 controller integration (`memory.max`, `pids.max`, `cpu.max`) + `setrlimit` enforcement
- [x] Raw `seccomp-bpf` filter (`PR_SET_NO_NEW_PRIVS`, `SECCOMP_MODE_FILTER`) blocking dangerous syscalls & non-local sockets
- [x] Wall-clock watchdog (`SIGKILL` process group) + bounded stdout/stderr capture + JSON report

## Phase 4: Security & Isolation Verification Suite
- [x] Integration tests verifying filesystem isolation, network/seccomp (`EPERM`), memory cap containment, output truncation, and hard timeout `SIGKILL`
- [x] Verified release binary overhead (~14 ms end-to-end)

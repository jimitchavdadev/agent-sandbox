# Implementation Plan — `agent-sandbox`

## Phase 1: Scaffold, Docs & Skills
- [x] Initialize standalone git repo and GitHub remote
- [x] Install project-local skills from `skills.sh`
- [x] Write `README.md`, `PLAN.md`, `STATE.md`, `AGENTS.md`

## Phase 2: Core CLI, Config & Namespace Isolation
- [ ] Typed JSON/CLI runner configuration (`parse-dont-validate`)
- [ ] `unshare(CLONE_NEWUSER | CLONE_NEWPID | CLONE_NEWNS | CLONE_NEWNET | CLONE_NEWIPC | CLONE_NEWUTS)` + `/proc/self/uid_map` / `gid_map` / `setgroups=deny`
- [ ] Child fork so target runs inside new PID namespace with isolated `/proc` and private writable `/work`

## Phase 3: Resource Caps, Timeouts & seccomp-bpf
- [ ] cgroups v2 controller integration (`memory.max`, `pids.max`, `cpu.max`) with explicit status reporting + `setrlimit` enforcement
- [ ] Raw `seccomp-bpf` filter (`PR_SET_NO_NEW_PRIVS`, `SECCOMP_MODE_FILTER`) blocking dangerous syscalls & non-local sockets
- [ ] Wall-clock watchdog (`SIGKILL` on timeout) and bounded stdout/stderr capture returning structured JSON execution report

## Phase 4: Security & Isolation Verification Suite
- [ ] Integration tests verifying: network isolation, filesystem isolation (host `/home` & `/etc/shadow` unreachable), fork-bomb (`RLIMIT_NPROC`/`pids`) containment, memory-hog (`RLIMIT_AS`) containment, seccomp syscall denial (`EPERM`), hard timeout kill
- [ ] Benchmark startup + execution overhead

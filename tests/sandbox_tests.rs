use std::fs;
use std::path::PathBuf;

use agent_sandbox::config::SandboxConfig;
use agent_sandbox::runner::run_sandboxed;

fn temp_workdir(name: &str) -> PathBuf {
    let dir = PathBuf::from(format!("/tmp/agent-sandbox-test-{}-{}", name, std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn test_basic_execution_and_fs_isolation() {
    let wd = temp_workdir("fs");
    fs::write(wd.join("hello.txt"), "sandbox-ok").unwrap();

    let cfg = SandboxConfig::new(
        vec![
            "/bin/sh".into(),
            "-c".into(),
            "cat /work/hello.txt && echo -n '|' && (ls /home 2>/dev/null || echo no-host-home)".into(),
        ],
        wd.clone(),
    )
    .unwrap();
    let res = run_sandboxed(&cfg).unwrap();
    assert_eq!(res.exit_code, 0, "stderr: {}", res.stderr);
    assert_eq!(res.stdout.trim(), "sandbox-ok|no-host-home");
    let _ = fs::remove_dir_all(&wd);
}

#[test]
fn test_hard_timeout_kills_process() {
    let wd = temp_workdir("timeout");
    let mut cfg = SandboxConfig::new(vec!["/bin/sh".into(), "-c".into(), "sleep 30".into()], wd.clone()).unwrap();
    cfg.timeout_ms = 200;
    let res = run_sandboxed(&cfg).unwrap();
    assert!(res.timed_out, "expected timeout, got {:?}", res);
    assert_eq!(res.signal, Some(libc::SIGKILL));
    assert!(res.duration_ms < 2000);
    let _ = fs::remove_dir_all(&wd);
}

#[test]
fn test_network_and_seccomp_isolation() {
    let wd = temp_workdir("seccomp");
    let mut cfg = SandboxConfig::new(
        vec![
            "python3".into(),
            "-c".into(),
            "import socket\ntry:\n  socket.socket(socket.AF_INET, socket.SOCK_STREAM)\n  print('ALLOWED')\nexcept PermissionError:\n  print('BLOCKED_EPERM')\nexcept OSError as e:\n  print('BLOCKED', e.errno)".into(),
        ],
        wd.clone(),
    )
    .unwrap();
    cfg.memory_mb = 512;
    let res = run_sandboxed(&cfg).unwrap();
    assert_eq!(res.exit_code, 0, "stderr: {}", res.stderr);
    assert!(res.stdout.contains("BLOCKED_EPERM"), "stdout was: {}", res.stdout);
    let _ = fs::remove_dir_all(&wd);
}

#[test]
fn test_memory_cap_enforced() {
    let wd = temp_workdir("mem");
    let mut cfg = SandboxConfig::new(
        vec![
            "python3".into(),
            "-c".into(),
            "try:\n  a = bytearray(200 * 1024 * 1024)\n  print('ALLOC_OK')\nexcept MemoryError:\n  print('OOM_CAUGHT')".into(),
        ],
        wd.clone(),
    )
    .unwrap();
    cfg.memory_mb = 96;
    let res = run_sandboxed(&cfg).unwrap();
    assert!(
        res.stdout.contains("OOM_CAUGHT") || res.exit_code != 0,
        "expected OOM containment, got exit={} stdout={} stderr={}",
        res.exit_code,
        res.stdout,
        res.stderr
    );
    let _ = fs::remove_dir_all(&wd);
}

#[test]
fn test_output_cap_truncation() {
    let wd = temp_workdir("outcap");
    let mut cfg = SandboxConfig::new(
        vec!["/bin/sh".into(), "-c".into(), "yes abcdefgh | head -n 5000".into()],
        wd.clone(),
    )
    .unwrap();
    cfg.max_output_bytes = 512;
    let res = run_sandboxed(&cfg).unwrap();
    assert_eq!(res.exit_code, 0, "stderr: {}", res.stderr);
    assert!(res.stdout_truncated);
    assert!(res.stdout.len() <= 512);
    let _ = fs::remove_dir_all(&wd);
}

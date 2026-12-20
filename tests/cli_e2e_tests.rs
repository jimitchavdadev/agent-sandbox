use std::fs;
use std::path::PathBuf;
use std::process::Command;

#[test]
fn test_cli_json_and_timeout_exit_code() {
    let bin = env!("CARGO_BIN_EXE_agent-sandbox");
    let wd = PathBuf::from(format!("/tmp/agent-sandbox-cli-e2e-{}", std::process::id()));
    let _ = fs::remove_dir_all(&wd);
    fs::create_dir_all(&wd).unwrap();

    let ok_out = Command::new(bin)
        .args([
            "run", "--json",
            "--workdir", wd.to_str().unwrap(),
            "--timeout-ms", "1500",
            "--memory-mb", "128",
            "--pids", "16",
            "--", "/bin/sh", "-c", "echo cli-e2e-pass",
        ])
        .output()
        .unwrap();
    assert!(ok_out.status.success());
    let stdout = String::from_utf8_lossy(&ok_out.stdout);
    assert!(stdout.contains("\"exit_code\": 0"));
    assert!(stdout.contains("cli-e2e-pass"));

    let to_out = Command::new(bin)
        .args([
            "run", "--json",
            "--workdir", wd.to_str().unwrap(),
            "--timeout-ms", "150",
            "--", "/bin/sh", "-c", "sleep 10",
        ])
        .output()
        .unwrap();
    assert_eq!(to_out.status.code(), Some(124));
    assert!(String::from_utf8_lossy(&to_out.stdout).contains("\"timed_out\": true"));

    let _ = fs::remove_dir_all(&wd);
}

use std::env;
use std::path::PathBuf;
use std::process;

use crate::config::SandboxConfig;

pub struct CliOptions {
    pub config: SandboxConfig,
    pub json_output: bool,
}

pub fn parse_cli() -> Result<CliOptions, String> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() || matches!(args[0].as_str(), "--help" | "-h") {
        print_help();
        process::exit(0);
    }
    let start_idx = if args[0] == "run" { 1 } else { 0 };

    let mut workdir = env::current_dir().map_err(|e| e.to_string())?;
    let mut timeout_ms = 5_000u64;
    let mut memory_mb = 256u64;
    let mut max_pids = 32u64;
    let mut cpu_quota_pct = 100u64;
    let mut max_output_bytes = 256 * 1024usize;
    let mut allow_network = false;
    let mut enable_seccomp = true;
    let mut enable_pivot_root = true;
    let mut json_output = false;
    let mut cmd_start = None;

    let mut i = start_idx;
    while i < args.len() {
        match args[i].as_str() {
            "--" => {
                cmd_start = Some(i + 1);
                break;
            }
            "--workdir" => {
                i += 1;
                workdir = PathBuf::from(args.get(i).ok_or("--workdir requires path")?);
            }
            "--timeout-ms" => {
                i += 1;
                timeout_ms = args.get(i).ok_or("--timeout-ms requires value")?.parse().map_err(|_| "bad --timeout-ms")?;
            }
            "--memory-mb" => {
                i += 1;
                memory_mb = args.get(i).ok_or("--memory-mb requires value")?.parse().map_err(|_| "bad --memory-mb")?;
            }
            "--pids" => {
                i += 1;
                max_pids = args.get(i).ok_or("--pids requires value")?.parse().map_err(|_| "bad --pids")?;
            }
            "--cpu-pct" => {
                i += 1;
                cpu_quota_pct = args.get(i).ok_or("--cpu-pct requires value")?.parse().map_err(|_| "bad --cpu-pct")?;
            }
            "--max-output-bytes" => {
                i += 1;
                max_output_bytes = args.get(i).ok_or("--max-output-bytes requires value")?.parse().map_err(|_| "bad --max-output-bytes")?;
            }
            "--allow-net" => allow_network = true,
            "--no-seccomp" => enable_seccomp = false,
            "--no-pivot-root" => enable_pivot_root = false,
            "--json" => json_output = true,
            "--help" | "-h" => {
                print_help();
                process::exit(0);
            }
            other if !other.starts_with('-') => {
                cmd_start = Some(i);
                break;
            }
            other => return Err(format!("unknown flag: {}", other)),
        }
        i += 1;
    }

    let idx = cmd_start.ok_or("missing command after '--'")?;
    let command = args[idx..].to_vec();
    let mut cfg = SandboxConfig::new(command, workdir)?;
    cfg.timeout_ms = timeout_ms;
    cfg.memory_mb = memory_mb;
    cfg.max_pids = max_pids;
    cfg.cpu_quota_pct = cpu_quota_pct;
    cfg.max_output_bytes = max_output_bytes;
    cfg.allow_network = allow_network;
    cfg.enable_seccomp = enable_seccomp;
    cfg.enable_pivot_root = enable_pivot_root;

    Ok(CliOptions { config: cfg, json_output })
}

fn print_help() {
    println!(
        "Usage: agent-sandbox run [options] -- <command> [args...]\n\
         Options:\n\
           --workdir <dir>         Host directory mapped to /work (default: cwd)\n\
           --timeout-ms <ms>       Hard wall-clock SIGKILL timeout (default: 5000)\n\
           --memory-mb <mb>        Memory limit via cgroup/rlimit (default: 256)\n\
           --pids <n>              Max processes/threads (default: 32)\n\
           --cpu-pct <pct>         CPU quota percent via cgroups v2 (default: 100)\n\
           --max-output-bytes <n>  Max stdout/stderr capture bytes (default: 262144)\n\
           --allow-net             Keep host network access (default: isolated)\n\
           --no-seccomp            Disable seccomp-bpf filter\n\
           --no-pivot-root         Skip pivot_root filesystem isolation\n\
           --json                  Emit structured JSON result"
    );
}

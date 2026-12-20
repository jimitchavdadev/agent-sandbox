use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct SandboxConfig {
    pub command: Vec<String>,
    pub workdir: PathBuf,
    pub timeout_ms: u64,
    pub memory_mb: u64,
    pub max_pids: u64,
    pub cpu_quota_pct: u64,
    pub max_output_bytes: usize,
    pub max_file_bytes: u64,
    pub allow_network: bool,
    pub enable_seccomp: bool,
    pub enable_pivot_root: bool,
}

impl SandboxConfig {
    pub fn new(command: Vec<String>, workdir: PathBuf) -> Result<Self, String> {
        if command.is_empty() {
            return Err("command cannot be empty".to_string());
        }
        Ok(Self {
            command,
            workdir,
            timeout_ms: 5_000,
            memory_mb: 256,
            max_pids: 32,
            cpu_quota_pct: 100,
            max_output_bytes: 256 * 1024,
            max_file_bytes: 16 * 1024 * 1024,
            allow_network: false,
            enable_seccomp: true,
            enable_pivot_root: true,
        })
    }
}

#[derive(Debug, Clone)]
pub struct ExecutionResult {
    pub exit_code: i32,
    pub signal: Option<i32>,
    pub timed_out: bool,
    pub duration_ms: u64,
    pub stdout: String,
    pub stderr: String,
    pub stdout_truncated: bool,
    pub stderr_truncated: bool,
    pub cgroup_applied: bool,
    pub cgroup_note: String,
}

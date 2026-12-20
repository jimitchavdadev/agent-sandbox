use std::fs;
use std::path::{Path, PathBuf};

use crate::config::SandboxConfig;

pub struct CgroupGuard {
    pub path: Option<PathBuf>,
    pub applied: bool,
    pub note: String,
}

impl Drop for CgroupGuard {
    fn drop(&mut self) {
        if let Some(ref p) = self.path {
            let _ = fs::remove_dir(p);
        }
    }
}

fn find_writable_cgroup_base() -> Option<PathBuf> {
    let uid = unsafe { libc::getuid() };
    let systemd_user = PathBuf::from(format!(
        "/sys/fs/cgroup/user.slice/user-{}.slice/user@{}.service",
        uid, uid
    ));
    if systemd_user.is_dir() && fs::metadata(&systemd_user).is_ok() {
        let probe = systemd_user.join("agent-sandbox-pool");
        if probe.is_dir() || fs::create_dir(&probe).is_ok() {
            return Some(probe);
        }
    }

    if let Ok(raw) = fs::read_to_string("/proc/self/cgroup") {
        for line in raw.lines() {
            if let Some(rel) = line.strip_prefix("0::") {
                let candidate = PathBuf::from("/sys/fs/cgroup")
                    .join(rel.trim_start_matches('/'))
                    .parent()
                    .map(Path::to_path_buf)?;
                let probe = candidate.join("agent-sandbox-pool");
                if probe.is_dir() || fs::create_dir(&probe).is_ok() {
                    return Some(probe);
                }
            }
        }
    }
    None
}

pub fn attach_cgroup(pid: libc::pid_t, cfg: &SandboxConfig) -> CgroupGuard {
    let Some(pool) = find_writable_cgroup_base() else {
        return CgroupGuard {
            path: None,
            applied: false,
            note: "no delegated writable cgroup v2 root; enforced via rlimits".to_string(),
        };
    };

    // Enable controllers on pool if available (best-effort; kernel may already expose them)
    let _ = fs::write(pool.join("cgroup.subtree_control"), "+cpu +memory +pids");

    let run_dir = pool.join(format!("run-{}-{}", std::process::id(), pid));
    if let Err(e) = fs::create_dir(&run_dir) {
        return CgroupGuard {
            path: None,
            applied: false,
            note: format!("cgroup mkdir failed ({}); enforced via rlimits", e),
        };
    }

    let mut enabled = Vec::new();
    let mem_bytes = cfg.memory_mb.saturating_mul(1024 * 1024);
    if fs::write(run_dir.join("memory.max"), mem_bytes.to_string()).is_ok() {
        enabled.push(format!("memory.max={}M", cfg.memory_mb));
    }
    if fs::write(run_dir.join("pids.max"), cfg.max_pids.to_string()).is_ok() {
        enabled.push(format!("pids.max={}", cfg.max_pids));
    }
    let period_us = 100_000u64;
    let quota_us = (cfg.cpu_quota_pct.max(1) * period_us) / 100;
    if fs::write(run_dir.join("cpu.max"), format!("{} {}", quota_us, period_us)).is_ok() {
        enabled.push(format!("cpu.max={}%", cfg.cpu_quota_pct));
    }

    match fs::write(run_dir.join("cgroup.procs"), pid.to_string()) {
        Ok(()) => CgroupGuard {
            path: Some(run_dir),
            applied: !enabled.is_empty(),
            note: if enabled.is_empty() {
                "attached to cgroup v2 without delegated controllers; rlimits active".to_string()
            } else {
                format!("cgroup v2 active ({})", enabled.join(", "))
            },
        },
        Err(e) => {
            let _ = fs::remove_dir(&run_dir);
            CgroupGuard {
                path: None,
                applied: false,
                note: format!("cgroup.procs write failed ({}); enforced via rlimits", e),
            }
        }
    }
}

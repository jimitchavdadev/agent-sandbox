use crate::config::SandboxConfig;

fn set_limit(resource: libc::__rlimit_resource_t, soft: u64, hard: u64) -> Result<(), String> {
    let lim = libc::rlimit { rlim_cur: soft, rlim_max: hard };
    let rc = unsafe { libc::setrlimit(resource, &lim) };
    if rc != 0 {
        return Err(format!(
            "setrlimit({}) failed: {}",
            resource,
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

pub fn apply_rlimits(cfg: &SandboxConfig) -> Result<(), String> {
    let mem_bytes = cfg.memory_mb.saturating_mul(1024 * 1024);
    set_limit(libc::RLIMIT_AS, mem_bytes, mem_bytes)?;

    let cpu_secs = ((cfg.timeout_ms + 999) / 1000).max(1);
    set_limit(libc::RLIMIT_CPU, cpu_secs, cpu_secs + 1)?;
    set_limit(libc::RLIMIT_FSIZE, cfg.max_file_bytes, cfg.max_file_bytes)?;
    set_limit(libc::RLIMIT_NOFILE, 128, 128)?;
    // Note: RLIMIT_NPROC is per-UID across namespaces, so we clamp only if requested <= current soft or rely on cgroup pids.max.
    let mut cur = libc::rlimit { rlim_cur: 0, rlim_max: 0 };
    if unsafe { libc::getrlimit(libc::RLIMIT_NPROC, &mut cur) } == 0 {
        let target = cfg.max_pids.max(64).min(cur.rlim_max);
        let _ = set_limit(libc::RLIMIT_NPROC, target, cur.rlim_max);
    }
    set_limit(libc::RLIMIT_CORE, 0, 0)?;
    Ok(())
}

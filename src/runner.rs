use std::ffi::CString;
use std::fs;
use std::io::Read;
use std::os::fd::FromRawFd;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use crate::cgroup::attach_cgroup;
use crate::config::{ExecutionResult, SandboxConfig};
use crate::namespace::{enter_user_and_namespaces, setup_isolated_rootfs};
use crate::rlimit::apply_rlimits;
use crate::seccomp::apply_seccomp;

fn make_pipe() -> Result<(libc::c_int, libc::c_int), String> {
    let mut fds = [0 as libc::c_int; 2];
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        return Err(format!("pipe2 failed: {}", std::io::Error::last_os_error()));
    }
    Ok((fds[0], fds[1]))
}

fn read_bounded(fd: libc::c_int, limit: usize) -> (String, bool) {
    let mut file = unsafe { fs::File::from_raw_fd(fd) };
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let mut truncated = false;
    loop {
        match file.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                if buf.len() < limit {
                    let take = (limit - buf.len()).min(n);
                    buf.extend_from_slice(&chunk[..take]);
                    if take < n {
                        truncated = true;
                    }
                } else {
                    truncated = true;
                }
            }
            Err(_) => break,
        }
    }
    (String::from_utf8_lossy(&buf).into_owned(), truncated)
}

pub fn run_sandboxed(cfg: &SandboxConfig) -> Result<ExecutionResult, String> {
    if !cfg.workdir.is_dir() {
        return Err(format!("workdir does not exist: {}", cfg.workdir.display()));
    }
    let stage_dir = PathBuf::from(format!("/tmp/agent-sandbox-stage-{}-{}", std::process::id(), Instant::now().elapsed().as_nanos()));
    fs::create_dir_all(&stage_dir).map_err(|e| e.to_string())?;

    let (out_r, out_w) = make_pipe()?;
    let (err_r, err_w) = make_pipe()?;
    let (sync_r, sync_w) = make_pipe()?;

    let start = Instant::now();
    let supervisor_pid = unsafe { libc::fork() };
    if supervisor_pid < 0 {
        return Err(format!("fork failed: {}", std::io::Error::last_os_error()));
    }

    if supervisor_pid == 0 {
        unsafe {
            libc::close(out_r);
            libc::close(err_r);
            libc::close(sync_w);
            libc::setpgid(0, 0);
        }
        // Wait for parent to attach cgroup before entering isolated user/pid namespaces
        let mut ack = [0u8; 1];
        let mut sync_file = unsafe { fs::File::from_raw_fd(sync_r) };
        let _ = sync_file.read(&mut ack);

        if let Err(e) = enter_user_and_namespaces(cfg.allow_network) {
            eprintln!("sandbox namespace error: {}", e);
            unsafe { libc::_exit(125) };
        }

        let target_pid = unsafe { libc::fork() };
        if target_pid < 0 {
            eprintln!("sandbox inner fork failed");
            unsafe { libc::_exit(125) };
        }
        if target_pid == 0 {
            unsafe {
                libc::dup2(out_w, libc::STDOUT_FILENO);
                libc::dup2(err_w, libc::STDERR_FILENO);
                libc::close(out_w);
                libc::close(err_w);
            }
            if let Err(e) = setup_isolated_rootfs(cfg, &stage_dir) {
                eprintln!("sandbox rootfs error: {}", e);
                unsafe { libc::_exit(126) };
            }
            if let Err(e) = apply_rlimits(cfg) {
                eprintln!("sandbox rlimit error: {}", e);
                unsafe { libc::_exit(126) };
            }
            if cfg.enable_seccomp {
                if let Err(e) = apply_seccomp(cfg) {
                    eprintln!("sandbox seccomp error: {}", e);
                    unsafe { libc::_exit(126) };
                }
            }
            let c_args: Vec<CString> = cfg.command.iter().map(|s| CString::new(s.as_bytes()).unwrap()).collect();
            let mut ptrs: Vec<*const libc::c_char> = c_args.iter().map(|s| s.as_ptr()).collect();
            ptrs.push(std::ptr::null());
            unsafe {
                libc::execvp(ptrs[0], ptrs.as_ptr());
                libc::_exit(127);
            }
        }

        unsafe {
            libc::close(out_w);
            libc::close(err_w);
        }
        let mut status: libc::c_int = 0;
        unsafe { libc::waitpid(target_pid, &mut status, 0) };
        let code = if libc::WIFEXITED(status) {
            libc::WEXITSTATUS(status)
        } else if libc::WIFSIGNALED(status) {
            128 + libc::WTERMSIG(status)
        } else {
            1
        };
        unsafe { libc::_exit(code) };
    }

    unsafe {
        libc::close(out_w);
        libc::close(err_w);
        libc::close(sync_r);
    }
    let cg = attach_cgroup(supervisor_pid, cfg);
    unsafe {
        let b = [1u8; 1];
        libc::write(sync_w, b.as_ptr() as *const libc::c_void, 1);
        libc::close(sync_w);
    }

    let deadline = start + Duration::from_millis(cfg.timeout_ms);
    let mut timed_out = false;
    let mut status: libc::c_int = 0;
    loop {
        let res = unsafe { libc::waitpid(supervisor_pid, &mut status, libc::WNOHANG) };
        if res == supervisor_pid {
            break;
        }
        if res < 0 {
            break;
        }
        if Instant::now() >= deadline {
            timed_out = true;
            unsafe {
                libc::kill(-supervisor_pid, libc::SIGKILL);
                libc::kill(supervisor_pid, libc::SIGKILL);
                libc::waitpid(supervisor_pid, &mut status, 0);
            }
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }

    let duration_ms = start.elapsed().as_millis() as u64;
    let (stdout, stdout_truncated) = read_bounded(out_r, cfg.max_output_bytes);
    let (stderr, stderr_truncated) = read_bounded(err_r, cfg.max_output_bytes);
    let _ = fs::remove_dir_all(&stage_dir);

    let (exit_code, signal) = if timed_out {
        (-1, Some(libc::SIGKILL))
    } else if libc::WIFEXITED(status) {
        let c = libc::WEXITSTATUS(status);
        if c > 128 { (c, Some(c - 128)) } else { (c, None) }
    } else if libc::WIFSIGNALED(status) {
        let sig = libc::WTERMSIG(status);
        (128 + sig, Some(sig))
    } else {
        (1, None)
    };

    Ok(ExecutionResult {
        exit_code,
        signal,
        timed_out,
        duration_ms,
        stdout,
        stderr,
        stdout_truncated,
        stderr_truncated,
        cgroup_applied: cg.applied,
        cgroup_note: cg.note.clone(),
    })
}

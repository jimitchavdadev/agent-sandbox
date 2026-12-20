use std::ffi::CString;
use std::fs;
use std::path::{Path, PathBuf};
use std::ptr;

use crate::config::SandboxConfig;

pub fn enter_user_and_namespaces(allow_network: bool) -> Result<(), String> {
    let uid = unsafe { libc::getuid() };
    let gid = unsafe { libc::getgid() };

    let mut flags = libc::CLONE_NEWUSER
        | libc::CLONE_NEWPID
        | libc::CLONE_NEWNS
        | libc::CLONE_NEWIPC
        | libc::CLONE_NEWUTS;
    if !allow_network {
        flags |= libc::CLONE_NEWNET;
    }

    if unsafe { libc::unshare(flags) } != 0 {
        return Err(format!("unshare failed: {}", std::io::Error::last_os_error()));
    }

    fs::write("/proc/self/setgroups", "deny")
        .map_err(|e| format!("write setgroups failed: {}", e))?;
    fs::write("/proc/self/uid_map", format!("0 {} 1\n", uid))
        .map_err(|e| format!("write uid_map failed: {}", e))?;
    fs::write("/proc/self/gid_map", format!("0 {} 1\n", gid))
        .map_err(|e| format!("write gid_map failed: {}", e))?;
    Ok(())
}

fn cstr(p: &Path) -> Result<CString, String> {
    CString::new(p.to_string_lossy().as_bytes()).map_err(|e| e.to_string())
}

fn mount_call(src: &str, dst: &Path, fstype: Option<&str>, flags: libc::c_ulong) -> Result<(), String> {
    let c_src = CString::new(src).map_err(|e| e.to_string())?;
    let c_dst = cstr(dst)?;
    let c_fs = fstype.map(CString::new).transpose().map_err(|e| e.to_string())?;
    let rc = unsafe {
        libc::mount(
            c_src.as_ptr(),
            c_dst.as_ptr(),
            c_fs.as_ref().map_or(ptr::null(), |s| s.as_ptr()),
            flags,
            ptr::null(),
        )
    };
    if rc != 0 {
        return Err(format!("mount {} -> {} failed: {}", src, dst.display(), std::io::Error::last_os_error()));
    }
    Ok(())
}

fn bind_mount(src: &Path, dst: &Path, readonly: bool) -> Result<(), String> {
    if src.is_dir() {
        fs::create_dir_all(dst).map_err(|e| e.to_string())?;
    } else if src.exists() {
        if let Some(p) = dst.parent() {
            fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        fs::write(dst, b"").map_err(|e| e.to_string())?;
    } else {
        return Ok(());
    }

    let c_src = cstr(src)?;
    let c_dst = cstr(dst)?;
    if unsafe { libc::mount(c_src.as_ptr(), c_dst.as_ptr(), ptr::null(), libc::MS_BIND | libc::MS_REC, ptr::null()) } != 0 {
        return Err(format!("bind mount {} -> {} failed: {}", src.display(), dst.display(), std::io::Error::last_os_error()));
    }
    if readonly {
        let _ = unsafe {
            libc::mount(
                ptr::null(),
                c_dst.as_ptr(),
                ptr::null(),
                libc::MS_BIND | libc::MS_REMOUNT | libc::MS_RDONLY | libc::MS_REC,
                ptr::null(),
            )
        };
    }
    Ok(())
}

pub fn setup_isolated_rootfs(cfg: &SandboxConfig, stage_dir: &Path) -> Result<(), String> {
    mount_call("none", Path::new("/"), None, libc::MS_REC | libc::MS_PRIVATE)?;

    if !cfg.enable_pivot_root {
        let _ = mount_call("proc", Path::new("/proc"), Some("proc"), libc::MS_NOSUID | libc::MS_NOEXEC | libc::MS_NODEV);
        std::env::set_current_dir(&cfg.workdir).map_err(|e| e.to_string())?;
        return Ok(());
    }

    let new_root = stage_dir.join("root");
    fs::create_dir_all(&new_root).map_err(|e| e.to_string())?;
    mount_call("tmpfs", &new_root, Some("tmpfs"), libc::MS_NOSUID | libc::MS_NODEV)?;

    for ro_dir in ["/bin", "/usr", "/lib", "/lib64"] {
        let p = Path::new(ro_dir);
        if p.exists() {
            let target = new_root.join(ro_dir.trim_start_matches('/'));
            if p.is_symlink() {
                if let Ok(link_target) = fs::read_link(p) {
                    let _ = std::os::unix::fs::symlink(link_target, &target);
                    continue;
                }
            }
            bind_mount(p, &target, true)?;
        }
    }

    let work_dst = new_root.join("work");
    bind_mount(&cfg.workdir, &work_dst, false)?;

    let tmp_dst = new_root.join("tmp");
    fs::create_dir_all(&tmp_dst).map_err(|e| e.to_string())?;
    mount_call("tmpfs", &tmp_dst, Some("tmpfs"), libc::MS_NOSUID | libc::MS_NODEV)?;

    let dev_dst = new_root.join("dev");
    fs::create_dir_all(&dev_dst).map_err(|e| e.to_string())?;
    for dev_node in ["null", "zero", "urandom"] {
        let host_dev = PathBuf::from("/dev").join(dev_node);
        if host_dev.exists() {
            bind_mount(&host_dev, &dev_dst.join(dev_node), false)?;
        }
    }

    let proc_dst = new_root.join("proc");
    fs::create_dir_all(&proc_dst).map_err(|e| e.to_string())?;
    mount_call("proc", &proc_dst, Some("proc"), libc::MS_NOSUID | libc::MS_NOEXEC | libc::MS_NODEV)?;

    let old_root = new_root.join("old_root");
    fs::create_dir_all(&old_root).map_err(|e| e.to_string())?;
    let c_new = cstr(&new_root)?;
    let c_old = cstr(&old_root)?;
    let rc = unsafe { libc::syscall(libc::SYS_pivot_root, c_new.as_ptr(), c_old.as_ptr()) };
    if rc != 0 {
        return Err(format!("pivot_root failed: {}", std::io::Error::last_os_error()));
    }

    std::env::set_current_dir("/work").map_err(|e| e.to_string())?;
    let c_slash_old = CString::new("/old_root").unwrap();
    unsafe { libc::umount2(c_slash_old.as_ptr(), libc::MNT_DETACH) };
    let _ = fs::remove_dir("/old_root");
    Ok(())
}

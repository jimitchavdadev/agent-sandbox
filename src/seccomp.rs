use crate::config::SandboxConfig;

#[repr(C)]
#[derive(Clone, Copy)]
struct SockFilter {
    code: u16,
    jt: u8,
    jf: u8,
    k: u32,
}

#[repr(C)]
struct SockFprog {
    len: u16,
    filter: *const SockFilter,
}

const BPF_LD: u16 = 0x00;
const BPF_W: u16 = 0x00;
const BPF_ABS: u16 = 0x20;
const BPF_JMP: u16 = 0x05;
const BPF_JEQ: u16 = 0x10;
const BPF_K: u16 = 0x00;
const BPF_RET: u16 = 0x06;

const SECCOMP_RET_KILL_PROCESS: u32 = 0x8000_0000;
const SECCOMP_RET_ERRNO: u32 = 0x0005_0000;
const SECCOMP_RET_ALLOW: u32 = 0x7fff_0000;

#[cfg(target_arch = "x86_64")]
const AUDIT_ARCH_CURRENT: u32 = 0xc000_003e;
#[cfg(target_arch = "aarch64")]
const AUDIT_ARCH_CURRENT: u32 = 0xc000_00b7;

const fn bpf_stmt(code: u16, k: u32) -> SockFilter {
    SockFilter { code, jt: 0, jf: 0, k }
}

const fn bpf_jump(code: u16, k: u32, jt: u8, jf: u8) -> SockFilter {
    SockFilter { code, jt, jf, k }
}

pub fn apply_seccomp(cfg: &SandboxConfig) -> Result<(), String> {
    let eperm = SECCOMP_RET_ERRNO | (libc::EPERM as u32);
    let mut filter: Vec<SockFilter> = Vec::with_capacity(64);

    // 1. Validate architecture: seccomp_data.arch is at offset 4
    filter.push(bpf_stmt(BPF_LD | BPF_W | BPF_ABS, 4));
    filter.push(bpf_jump(BPF_JMP | BPF_JEQ | BPF_K, AUDIT_ARCH_CURRENT, 1, 0));
    filter.push(bpf_stmt(BPF_RET | BPF_K, SECCOMP_RET_KILL_PROCESS));

    // 2. Load syscall number: seccomp_data.nr is at offset 0
    filter.push(bpf_stmt(BPF_LD | BPF_W | BPF_ABS, 0));

    let blocked_syscalls = [
        libc::SYS_ptrace,
        libc::SYS_mount,
        libc::SYS_umount2,
        libc::SYS_kexec_load,
        libc::SYS_kexec_file_load,
        libc::SYS_init_module,
        libc::SYS_finit_module,
        libc::SYS_delete_module,
        libc::SYS_bpf,
        libc::SYS_perf_event_open,
        libc::SYS_reboot,
        libc::SYS_swapon,
        libc::SYS_swapoff,
        libc::SYS_add_key,
        libc::SYS_keyctl,
        libc::SYS_request_key,
        libc::SYS_userfaultfd,
        libc::SYS_io_uring_setup,
        libc::SYS_personality,
        libc::SYS_unshare,
        libc::SYS_setns,
        libc::SYS_pivot_root,
    ];

    for nr in blocked_syscalls {
        filter.push(bpf_jump(BPF_JMP | BPF_JEQ | BPF_K, nr as u32, 0, 1));
        filter.push(bpf_stmt(BPF_RET | BPF_K, eperm));
    }

    // 3. When network is disabled, block non-local socket domains (AF_INET, AF_INET6, AF_PACKET, AF_NETLINK)
    if !cfg.allow_network {
        // idx 0: if not SYS_socket, skip 7 instructions directly to final ALLOW (idx 8)
        filter.push(bpf_jump(BPF_JMP | BPF_JEQ | BPF_K, libc::SYS_socket as u32, 0, 7));
        // idx 1: load seccomp_data.args[0] (socket domain) at offset 16
        filter.push(bpf_stmt(BPF_LD | BPF_W | BPF_ABS, 16));
        // idx 2..5: jump to idx 7 (RET EPERM) on blocked address families
        filter.push(bpf_jump(BPF_JMP | BPF_JEQ | BPF_K, libc::AF_INET as u32, 4, 0));
        filter.push(bpf_jump(BPF_JMP | BPF_JEQ | BPF_K, libc::AF_INET6 as u32, 3, 0));
        filter.push(bpf_jump(BPF_JMP | BPF_JEQ | BPF_K, libc::AF_PACKET as u32, 2, 0));
        filter.push(bpf_jump(BPF_JMP | BPF_JEQ | BPF_K, libc::AF_NETLINK as u32, 1, 0));
        // idx 6: other domains (e.g. AF_UNIX) allowed
        filter.push(bpf_stmt(BPF_RET | BPF_K, SECCOMP_RET_ALLOW));
        // idx 7: deny blocked socket domains with EPERM
        filter.push(bpf_stmt(BPF_RET | BPF_K, eperm));
    }

    filter.push(bpf_stmt(BPF_RET | BPF_K, SECCOMP_RET_ALLOW));

    unsafe {
        if libc::prctl(libc::PR_SET_NO_NEW_PRIVS, 1, 0, 0, 0) != 0 {
            return Err(format!("PR_SET_NO_NEW_PRIVS failed: {}", std::io::Error::last_os_error()));
        }
        let prog = SockFprog {
            len: filter.len() as u16,
            filter: filter.as_ptr(),
        };
        if libc::prctl(
            libc::PR_SET_SECCOMP,
            libc::SECCOMP_MODE_FILTER,
            &prog as *const SockFprog,
        ) != 0
        {
            return Err(format!("SECCOMP_MODE_FILTER failed: {}", std::io::Error::last_os_error()));
        }
    }
    Ok(())
}

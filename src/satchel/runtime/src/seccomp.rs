//! The list of things the kernel refuses to do for an app, as a small BPF program.
//! Everything else that needs care is already out of reach (no network, no
//! devices, no other processes); this makes the kernel itself a smaller target.
const LD: u16 = 0x20; // A = data[k]
const JEQ: u16 = 0x15;
const JGE: u16 = 0x35;
const JSET: u16 = 0x45;
const RET: u16 = 0x06;

const ALLOW: u32 = 0x7fff_0000;
const KILL: u32 = 0x8000_0000;
const ERRNO: u32 = 0x0005_0000;
const EPERM: u32 = 1;
const ENOSYS: u32 = 38;
const EAFNOSUPPORT: u32 = 97;

#[cfg(target_arch = "x86_64")]
mod sys {
    pub const ARCH: u32 = 0xc000_003e;
    pub const CLONE: u32 = 56;
    pub const IOCTL: u32 = 16;
    pub const SOCKET: u32 = 41;
    /// ptrace, syslog, personality is left alone, pivot_root, chroot, acct, mount, umount2,
    /// swapon, swapoff, reboot, sethostname, setdomainname, iopl, ioperm, init_module,
    /// delete_module, quotactl, kexec_load, add_key, request_key, keyctl, unshare,
    /// move_pages, perf_event_open, open_by_handle_at, setns, process_vm_readv/writev,
    /// finit_module, kexec_file_load, bpf, userfaultfd
    pub const REFUSED: &[u32] = &[
        101, 103, 155, 161, 163, 165, 166, 167, 168, 169, 170, 171, 172, 173, 175, 176, 179, 246, 248, 249, 250, 272, 279, 298, 304, 308, 310, 311, 313, 320, 321, 323,
    ];
}
#[cfg(target_arch = "aarch64")]
mod sys {
    pub const ARCH: u32 = 0xc000_00b7;
    pub const CLONE: u32 = 220;
    pub const IOCTL: u32 = 29;
    pub const SOCKET: u32 = 198;
    /// The same list with this processor's numbers.
    pub const REFUSED: &[u32] = &[
        117, 116, 41, 51, 89, 40, 39, 224, 225, 142, 161, 162, 105, 106, 60, 104, 217, 218, 219, 97, 239, 241, 265, 268, 270, 271, 273, 294, 280, 282,
    ];
}
/// io_uring_*, and mounting with the newer calls: the same numbers everywhere.
const REFUSED_NEW: &[u32] = &[425, 426, 427, 428, 429, 430, 431, 432, 433, 442];
const CLONE3: u32 = 435;
/// CLONE_NEWTIME, NS, CGROUP, UTS, IPC, USER, PID, NET
const NAMESPACES: u32 = 0x7e02_0080;
const TIOCSTI: u32 = 0x5412;
const TIOCLINUX: u32 = 0x541c;
const FAMILIES: &[u32] = &[1, 2, 10, 16]; // unix, IPv4, IPv6, netlink

fn op(code: u16, jt: u8, jf: u8, k: u32) -> [u8; 8] {
    let (c, k) = (code.to_ne_bytes(), k.to_ne_bytes());
    [c[0], c[1], jt, jf, k[0], k[1], k[2], k[3]]
}

pub fn program() -> Vec<u8> {
    let mut p = vec![op(LD, 0, 0, 4), op(JEQ, 1, 0, sys::ARCH), op(RET, 0, 0, KILL), op(LD, 0, 0, 0)];
    // x32 calls are numbered from 0x40000000 and would slip past the list.
    p.extend([op(JGE, 0, 1, 0x4000_0000), op(RET, 0, 0, KILL)]);
    for &n in sys::REFUSED.iter().chain(REFUSED_NEW) {
        p.extend([op(JEQ, 0, 1, n), op(RET, 0, 0, ERRNO | EPERM)]);
    }
    // Its flags are behind a pointer, so it cannot be checked; libc then uses clone.
    p.extend([op(JEQ, 0, 1, CLONE3), op(RET, 0, 0, ERRNO | ENOSYS)]);
    p.extend([op(JEQ, 0, 4, sys::CLONE), op(LD, 0, 0, 16), op(JSET, 0, 1, NAMESPACES), op(RET, 0, 0, ERRNO | EPERM), op(RET, 0, 0, ALLOW)]);
    p.extend([op(JEQ, 0, 5, sys::IOCTL), op(LD, 0, 0, 24), op(JEQ, 1, 0, TIOCSTI), op(JEQ, 0, 1, TIOCLINUX), op(RET, 0, 0, ERRNO | EPERM), op(RET, 0, 0, ALLOW)]);
    p.extend([op(JEQ, 1, 0, sys::SOCKET), op(RET, 0, 0, ALLOW), op(LD, 0, 0, 16)]);
    for &f in FAMILIES {
        p.extend([op(JEQ, 0, 1, f), op(RET, 0, 0, ALLOW)]);
    }
    p.push(op(RET, 0, 0, ERRNO | EAFNOSUPPORT));
    p.concat()
}

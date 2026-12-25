//! Counters of the processor for this thread in user mode, by the system calls themselves: instructions, cycles, missed branches, missed L1 data.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod real {
    use std::arch::asm;

    unsafe fn call(n: usize, a: [usize; 5]) -> isize {
        let r: isize;
        asm!("syscall", inlateout("rax") n as isize => r, in("rdi") a[0], in("rsi") a[1], in("rdx") a[2], in("r10") a[3], in("r8") a[4], out("rcx") _, out("r11") _);
        r
    }

    pub struct Counters([i32; 4]);

    impl Counters {
        pub fn new() -> Counters {
            // (type, config): hardware instructions, cycles, branch misses; cache L1D read miss.
            let kinds = [(0u32, 1u64), (0, 0), (0, 5), (3, 1 << 16)];
            Counters(kinds.map(|(kind, config)| {
                let mut attr = [0u8; 128];
                attr[0..4].copy_from_slice(&kind.to_le_bytes());
                attr[4..8].copy_from_slice(&128u32.to_le_bytes());
                attr[8..16].copy_from_slice(&config.to_le_bytes());
                attr[40..48].copy_from_slice(&(1u64 << 5 | 1 << 6).to_le_bytes()); // without kernel and hypervisor
                unsafe { call(298, [attr.as_ptr() as usize, 0, usize::MAX, usize::MAX, 0]) as i32 }
            }))
        }

        pub fn read(&self) -> [u64; 4] {
            self.0.map(|fd| {
                let mut x = 0u64;
                if fd >= 0 {
                    unsafe { call(0, [fd as usize, &mut x as *mut u64 as usize, 8, 0, 0]) };
                }
                x
            })
        }
    }
}

#[cfg(target_os = "macos")]
mod real {
    unsafe extern "C" {
        fn proc_pid_rusage(pid: i32, flavor: i32, out: *mut u64) -> i32;
        fn getpid() -> i32;
    }

    /// Of the whole process, kernel included: good enough to see where work goes, not for numbers in a report.
    pub struct Counters;
    impl Counters {
        pub fn new() -> Counters {
            Counters
        }
        pub fn read(&self) -> [u64; 4] {
            // rusage_info_v4: 16 bytes of uuid, then numbers; the 30th and 31st are instructions and cycles.
            let mut out = [0u64; 64];
            unsafe { proc_pid_rusage(getpid(), 4, out.as_mut_ptr()) };
            [out[2 + 29], out[2 + 30], 0, 0]
        }
    }
}

#[cfg(not(any(target_os = "macos", all(target_os = "linux", target_arch = "x86_64"))))]
mod real {
    pub struct Counters;
    impl Counters {
        pub fn new() -> Counters {
            Counters
        }
        pub fn read(&self) -> [u64; 4] {
            [0; 4]
        }
    }
}

pub use real::Counters;

// The one way to atomic numbers of 128 bits that is stable on x86-64. rustc without -O needs `-C target-cpu=x86-64-v2` to link it, so it prints the same if it does nothing.
#![allow(dead_code, unused_imports)]
#[cfg(all(target_arch = "x86_64", target_feature = "cmpxchg16b"))]
mod wide {
    use std::{arch::x86_64::cmpxchg16b, cell::UnsafeCell, sync::atomic::Ordering::*};
    #[repr(align(16))] struct Aligned(UnsafeCell<u128>); unsafe impl Sync for Aligned {}
    static A: Aligned = Aligned(UnsafeCell::new(5));
    #[target_feature(enable = "cmpxchg16b")] fn add(n: u128) -> u128 {
        let mut old = 0;
        loop { let x = unsafe { cmpxchg16b(A.0.get(), old, old + n, AcqRel, Acquire) }; if x == old { return x; } old = x; }
    }
    pub fn all() {
        unsafe {
            assert_eq!(cmpxchg16b(A.0.get(), 5, 1 << 77 | 9, SeqCst, SeqCst), 5); assert_eq!(cmpxchg16b(A.0.get(), 5, 3, SeqCst, Relaxed), 1 << 77 | 9);
            assert_eq!(add(1 << 64), 1 << 77 | 9);
            std::thread::scope(|s| for _ in 0..4 { s.spawn(|| for _ in 0..10_000 { add(1 << 64 | 1); }); });
            assert_eq!(add(0), (1 << 77 | 1 << 64 | 9) + 40_000 * (1 << 64 | 1));
        }
    }
}
fn main() {
    #[cfg(all(target_arch = "x86_64", target_feature = "cmpxchg16b"))]
    wide::all();
    println!("ok");
}

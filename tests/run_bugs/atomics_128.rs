// Atomic numbers of 128 bits were an illegal instruction. rustc needs `-C target-cpu=x86-64-v3` to run this on x86-64, so it prints the same if it does nothing.
#![feature(core_intrinsics)] #![cfg_attr(target_has_atomic = "128", feature(integer_atomics))]
#![allow(internal_features, dead_code)]
#[cfg(any(not(target_arch = "x86_64"), target_feature = "cmpxchg16b"))]
mod wide {
    use std::{cell::UnsafeCell, intrinsics::{AtomicOrdering::*, *}};
    #[repr(align(16))] pub struct Cell<T>(pub UnsafeCell<T>); unsafe impl<T> Sync for Cell<T> {}
    const BIG: u128 = 0x0123_4567_89ab_cdef_fedc_ba98_7654_3210;
    macro_rules! orders { ($($o:ident $l:ident $s:ident)*) => { $( unsafe {
        let c = Cell(UnsafeCell::new(BIG)); let p = c.0.get();
        assert_eq!(atomic_load::<u128, { $l }, false>(p), BIG);
        atomic_store::<u128, { $s }, false>(p, !BIG); assert_eq!(*p, !BIG);
        assert_eq!(atomic_xchg::<u128, { $o }>(p, 7), !BIG);
        assert_eq!(atomic_cxchg::<u128, { $o }, { $l }>(p, 7, 8), (7, true));
        assert_eq!(atomic_cxchg::<u128, { $o }, { $l }>(p, 7, 9), (8, false));
        assert_eq!(atomic_cxchg::<u128, { $o }, { $l }>(p, 8 | 1 << 64, 9), (8, false));
        while !atomic_cxchgweak::<u128, { $o }, { $l }>(p, 8, u64::MAX as u128).1 {}
        assert_eq!(atomic_xadd::<u128, u128, { $o }>(p, 1), u64::MAX as u128); assert_eq!(*p, 1 << 64);
        assert_eq!(atomic_xsub::<u128, u128, { $o }>(p, 1), 1 << 64); assert_eq!(*p, u64::MAX as u128);
        assert_eq!(atomic_xadd::<u128, u128, { $o }>(p, u128::MAX - 1), u64::MAX as u128); assert_eq!(*p, u64::MAX as u128 - 2);
        *p = BIG;
        assert_eq!(atomic_and::<u128, u128, { $o }>(p, !0 << 60), BIG); assert_eq!(*p, BIG >> 60 << 60);
        assert_eq!(atomic_or::<u128, u128, { $o }>(p, 5 << 70 | 1), BIG >> 60 << 60); *p = BIG;
        assert_eq!(atomic_xor::<u128, u128, { $o }>(p, !0), BIG); assert_eq!(atomic_nand::<u128, u128, { $o }>(p, 3 << 63), !BIG); assert_eq!(*p, !(!BIG & 3 << 63));
        *p = 1 << 127;
        assert_eq!(atomic_umax::<u128, { $o }>(p, 5), 1 << 127); assert_eq!(atomic_umin::<u128, { $o }>(p, 5 << 64), 1 << 127); assert_eq!(*p, 5 << 64);
        let q = p as *mut i128; *q = i128::MIN;
        assert_eq!(atomic_min::<i128, { $o }>(q, 5), i128::MIN); assert_eq!(atomic_max::<i128, { $o }>(q, -5 << 64), i128::MIN); assert_eq!(*q, -5 << 64);
        assert_eq!(atomic_xadd::<i128, i128, { $o }>(q, 5 << 64), -5 << 64); assert_eq!(*q, 0);
    } )* } }
    fn generic<T: Copy>(p: *mut T, v: T) -> (T, T) { unsafe { let old = atomic_xchg::<T, { SeqCst }>(p, v); (old, atomic_load::<T, { SeqCst }, false>(p)) } }
    /// The one way that is stable on x86-64.
    #[cfg(target_arch = "x86_64")] pub fn stable() {
        use std::{arch::x86_64::cmpxchg16b, sync::atomic::Ordering::*}; static A: Cell<u128> = Cell(UnsafeCell::new(5));
        #[target_feature(enable = "cmpxchg16b")] fn add(n: u128) -> u128 {
            let mut old = 0;
            loop { let x = unsafe { cmpxchg16b(A.0.get(), old, old + n, AcqRel, Acquire) }; if x == old { return x; } old = x; }
        }
        unsafe {
            assert_eq!(cmpxchg16b(A.0.get(), 5, 1 << 77 | 9, SeqCst, SeqCst), 5); assert_eq!(cmpxchg16b(A.0.get(), 5, 3, SeqCst, Relaxed), 1 << 77 | 9); assert_eq!(add(1 << 64), 1 << 77 | 9);
            std::thread::scope(|s| for _ in 0..4 { s.spawn(|| for _ in 0..10_000 { add(1 << 64 | 1); }); });
            assert_eq!(add(0), (1 << 77 | 1 << 64 | 9) + 40_000 * (1 << 64 | 1));
        }
    }
    static ALL: Cell<u128> = Cell(UnsafeCell::new(0));
    // It has no other use of the four registers that the instruction needs.
    #[inline(never)] fn among(p: *mut u128, a: [u64; 6], f: [f64; 3]) -> (u128, u64, f64) {
        let [b, c, d, e, g, h] = a.map(|x| x ^ 1); let old = unsafe { atomic_cxchg::<u128, { SeqCst }, { SeqCst }>(p, b as u128, c as u128) }.0;
        (old, b + 3 * c + 5 * d + 7 * e + 9 * g + 11 * h, f[0] + 2. * f[1] + 4. * f[2])
    }
    pub fn all() {
        orders! { Relaxed Relaxed Relaxed Acquire Acquire Relaxed Release Relaxed Release AcqRel Acquire Release SeqCst SeqCst SeqCst }
        let c = Cell(UnsafeCell::new(BIG)); assert_eq!(generic(c.0.get(), 3), (BIG, 3)); assert_eq!(generic(c.0.get() as *mut i128, -3), (3, -3));
        unsafe { *c.0.get() = 11; } assert_eq!(among(c.0.get(), [10, 21, 32, 43, 54, 65], [1.5, 2.5, 3.5]), (11, 11 + 60 + 165 + 294 + 495 + 704, 20.5)); assert_eq!(generic(c.0.get(), 0).0, 20);
        // Both halves change at once: whoever reads sees them equal.
        #[cfg(not(target_family = "wasm"))]
        std::thread::scope(|s| {
            for _ in 0..4 { s.spawn(|| for _ in 0..20_000 { unsafe { atomic_xadd::<u128, u128, { Relaxed }>(ALL.0.get(), 1 << 64 | 1); let x = atomic_load::<u128, { Relaxed }, false>(ALL.0.get()); assert_eq!(x as u64, (x >> 64) as u64); } }); }
        });
        #[cfg(not(target_family = "wasm"))]
        assert_eq!(unsafe { *ALL.0.get() }, 80_000 << 64 | 80_000);
        #[cfg(target_has_atomic = "128")] {
            use std::sync::atomic::{AtomicU128, AtomicI128, Ordering::*}; static A: AtomicU128 = AtomicU128::new(BIG);
            assert_eq!((A.fetch_add(1, SeqCst), A.swap(5, AcqRel), A.compare_exchange(5, BIG, SeqCst, Relaxed), A.load(Acquire)), (BIG, BIG + 1, Ok(5), BIG));
            assert_eq!((AtomicI128::new(-1).fetch_max(3, SeqCst), AtomicI128::new(-1).into_inner()), (-1, -1));
        }
    }
}
fn main() {
    #[cfg(any(not(target_arch = "x86_64"), target_feature = "cmpxchg16b"))]
    wide::all();
    #[cfg(all(target_arch = "x86_64", target_feature = "cmpxchg16b"))]
    wide::stable();
    println!("ok");
}

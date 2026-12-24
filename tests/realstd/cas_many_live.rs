// `compare_exchange` where the new value is not in a register, and `rdx`, through which it goes on x86-64, holds another one. Those with fewer values do not get there.
#![feature(core_intrinsics)]
#![allow(internal_features)]
use std::intrinsics::{atomic_cxchg, AtomicOrdering::SeqCst as S};
use std::sync::atomic::AtomicU64;
#[inline(never)]
fn f(cell: &AtomicU64, p0: u64, p1: u64, p2: u64, p3: u64, p4: u64) -> u64 {
    let mut v0 = p2.wrapping_mul(3);
    let mut v1 = p1.wrapping_mul(4);
    let mut v2 = p3.wrapping_mul(5);
    let mut v3 = p0.wrapping_mul(6);
    let mut v4 = p2.wrapping_mul(7);
    let mut v5 = p3.wrapping_mul(8);
    let mut v6 = p2.wrapping_mul(9);
    let mut v7 = p3.wrapping_mul(10);
    let mut v8 = p4.wrapping_mul(11);
    let mut v9 = p1.wrapping_mul(12);
    let mut v10 = p4.wrapping_mul(13);
    for i in 0..p0 {
        let r = match unsafe { atomic_cxchg::<_, { S }, { S }>(cell.as_ptr(), v0, v10) } { (x, true) => x, (x, false) => x ^ 1 };
        v0 = v0.wrapping_add(v9 ^ r);
        v1 = v1.wrapping_add(v2 ^ r);
        v2 = v2.wrapping_add(v7 ^ r);
        v3 = v3.wrapping_add(v5 ^ r);
        v4 = v4.wrapping_add(v2 ^ r);
        v5 = v5.wrapping_add(v5 ^ r);
        v6 = v6.wrapping_add(v3 ^ r);
        v7 = v7.wrapping_add(v0 ^ r);
        v8 = v8.wrapping_add(v9 ^ r);
        v9 = v9.wrapping_add(v3 ^ r);
        v10 = v10.wrapping_add(v1 ^ r);
    }
    v0 ^ v1 ^ v2 ^ v3 ^ v4 ^ v5 ^ v6 ^ v7 ^ v8 ^ v9 ^ v10 ^ p0 ^ p1 ^ p2 ^ p3 ^ p4
}
fn main() { println!("{}", f(&AtomicU64::new(9), 100, 101, 102, 103, 104)); }

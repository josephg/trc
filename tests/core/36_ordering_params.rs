// Enums as types of const parameters, and the atomic intrinsics as the real core calls them.
#![feature(core_intrinsics, adt_const_params)]
#![allow(internal_features)]
use std::intrinsics::{self, AtomicOrdering as AO};
use std::marker::ConstParamTy;
#[derive(PartialEq, Eq, ConstParamTy, Clone, Copy)] enum Dir { Up, Down = 7 }
fn step<const D: Dir>(x: i32) -> i32 { match D { Dir::Up => x + 1, Dir::Down => x - 1 } }
struct W<const D: Dir>(i32);
impl W<{ Dir::Up }> { fn go(&self) -> i32 { self.0 + 100 } }
impl W<{ Dir::Down }> { fn go(&self) -> i32 { self.0 - 100 } }
unsafe fn gen<T: Copy, const O: AO>(p: *mut T, v: T) -> T { intrinsics::atomic_xchg::<T, O>(p, v) }
extern "C" { fn putchar(c: i32) -> i32; }
fn p(x: i64) { unsafe { if x < 0 { putchar(45); } let mut n = x.unsigned_abs(); let mut d = 1; while n / d > 9 { d *= 10; } while d > 0 { putchar(48 + (n / d) as i32); n %= d; d /= 10; } putchar(10); } }
fn main() { unsafe {
    let mut x = 5u32; let m = &mut x as *mut u32;
    p(intrinsics::atomic_load::<u32, { AO::Relaxed }, false>(m) as i64);
    intrinsics::atomic_store::<u32, { AO::Release }, false>(m, 9);
    p(intrinsics::atomic_xadd::<u32, u32, { AO::AcqRel }>(m, 3) as i64);
    p(intrinsics::atomic_xsub::<u32, u32, { AO::SeqCst }>(m, 20) as i64);
    p(intrinsics::atomic_nand::<u32, u32, { AO::SeqCst }>(m, 6) as i64);
    let (a, b) = intrinsics::atomic_cxchg::<u32, { AO::SeqCst }, { AO::Relaxed }>(m, 1, 2); p(a as i64); p(b as i64);
    p(gen::<u32, { AO::Acquire }>(m, 77) as i64);
    let mut i = -5i8; let q = &mut i as *mut i8;
    p(intrinsics::atomic_max::<i8, { AO::SeqCst }>(q, 3) as i64); p(*q as i64);
    p(intrinsics::atomic_min::<i8, { AO::SeqCst }>(q, -9) as i64); p(*q as i64);
    let mut u = 250u8; let q = &mut u as *mut u8;
    p(intrinsics::atomic_umax::<u8, { AO::SeqCst }>(q, 3) as i64); p(*q as i64);
    let mut r: *const i32 = &7; p(*intrinsics::atomic_load::<*const i32, { AO::Acquire }, false>(&raw mut r) as i64);
    intrinsics::atomic_fence::<{ AO::SeqCst }>(); intrinsics::atomic_singlethreadfence::<{ AO::Release }>();
}
    p(step::<{ Dir::Up }>(1) as i64); p(step::<{ Dir::Down }>(1) as i64); p(W::<{ Dir::Up }>(1).go() as i64); p(W::<{ Dir::Down }>(1).go() as i64);
}

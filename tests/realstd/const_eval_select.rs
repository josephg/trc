// const_eval_select calls one fn at run time and another in constants, also from generic fns, with arguments of all kinds, and passes the place of the caller on.
#![feature(core_intrinsics, const_eval_select)]
#![allow(internal_features)]
use std::intrinsics::const_eval_select;
#[derive(Clone, Copy)] struct Big { a: u64, b: [u32; 5], c: &'static str }
const fn c0() -> u32 { 1 } fn r0() -> u32 { 2 }
const fn sel0() -> u32 { const_eval_select((), c0, r0) }
const fn c3(x: u8, y: &'static str, z: Big) -> u64 { x as u64 + y.len() as u64 + z.a + z.b[4] as u64 } fn r3(x: u8, y: &'static str, z: Big) -> u64 { 1000 * (x as u64 + y.len() as u64 + z.a + z.b[4] as u64 + z.c.len() as u64) }
const fn sel3(x: u8, z: Big) -> u64 { const_eval_select((x, "four", z), c3, r3) }
const fn cg<T: Copy>(x: *const T, _: ()) -> usize { let _ = x; 7 } fn rg<T: Copy>(x: *const T, _: ()) -> usize { x as usize % align_of::<T>() + size_of::<T>() }
const fn selg<T: Copy>(x: &T) -> usize { const_eval_select((x as *const T, ()), cg::<T>, rg::<T>) }
const fn cw(x: Big) -> Big { x } fn rw(mut x: Big) -> Big { x.b[0] += 1; x.c = "run"; x }
const fn selw(x: Big) -> Big { const_eval_select((x,), cw, rw) }
const fn ct(_: u8) -> u32 { 0 } #[track_caller] fn rt(_: u8) -> u32 { std::panic::Location::caller().line() }
#[track_caller] const fn selt() -> u32 { const_eval_select((1u8,), ct, rt) }
const fn cn(_: bool) {} fn rn(x: bool) { if x { println!("at run time"); } }
const fn seln(x: bool) { const_eval_select((x,), cn, rn) }
const B: Big = Big { a: 10, b: [1, 2, 3, 4, 5], c: "big" };
const K: (u32, u64, usize, &str, u32) = { seln(true); (sel0(), sel3(3, B), selg(&5u16), selw(B).c, selt()) };
static mut N: u32 = 0;
fn count() -> u8 { unsafe { N += 1; N as u8 } }
fn main() {
    println!("{:?}", K);
    let w = selw(B);
    println!("{} {} {} {} {} {}", sel0(), sel3(3, B), selg(&5u16), selg(&B), w.c, w.b[0]);
    println!("{}", selt());
    seln(true); seln(false);
    println!("{} {}", sel3(count(), B), sel3(count(), selw(B)));
    let v = vec![1u8, 2, 3]; println!("{:?} {}", unsafe { v.get_unchecked(1..) }, "abc".is_ascii());
    const M: Option<usize> = { let b = b"ab\0c"; match std::ffi::CStr::from_bytes_until_nul(b) { Ok(c) => Some(c.count_bytes()), Err(_) => None } };
    println!("{:?}", M);
}

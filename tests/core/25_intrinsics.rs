// Generic use of intrinsics, unused results, closures, transmute of all kinds.
extern "C" { fn exit(c: i32) -> !; }
use std::mem::transmute;
fn ck(b: bool, c: i32) { if !b { unsafe { exit(c) } } }
#[derive(Clone, Copy, PartialEq)] struct P { a: u16, b: u16 }
#[repr(u8)] #[derive(Clone, Copy, PartialEq)] enum E { A, B, C }
fn app<T, U>(x: T, f: fn(T) -> U) -> U { f(x) }
fn any<T: Copy, U: Copy, F: Fn(T) -> U>(x: T, f: F) -> U { f(x) }
fn id<T>(x: T) -> T { let _ = 5u32.count_ones(); x }
fn main() {
    ck(app(12u32, u32::count_ones) == 2, 1); ck(app(-2.5f64, f64::abs) == 2.5, 2); ck(any(7u8, |x| x.leading_zeros() + x.rotate_left(3) as u32) == 61, 3);
    unsafe {
        ck(transmute::<f32, u32>(1.0) == 0x3f800000 && transmute::<u64, f64>(0x3ff0000000000000) == 1.0 && transmute::<u32, i32>(!0) == -1 && transmute::<i8, u8>(-1) == 255, 4);
        ck(transmute::<P, u32>(P { a: 1, b: 2 }) == 0x20001 && transmute::<u32, P>(0x30004) == P { a: 4, b: 3 }, 5);
        ck(transmute::<u8, E>(1) == E::B && transmute::<E, u8>(E::C) == 2 && transmute::<bool, u8>(true) == 1 && transmute::<u32, char>(65) == 'A', 6);
        let x = 5i32; let p = &x as *const i32; ck(*transmute::<*const i32, &i32>(p) == 5 && transmute::<usize, *const i32>(p as usize) == p, 7);
        let f: fn(u32) -> u32 = transmute(u32::count_ones as fn(u32) -> u32); ck(f(7) == 3, 8);
        ck(transmute::<[u8; 4], u32>([1, 0, 0, 0]) == 1 && transmute::<[f32; 2], [u32; 2]>([0.0, 1.0])[1] == 0x3f800000 && transmute::<u128, [u64; 2]>(5)[0] == 5, 9);
    }
    let k = id(3u32); let mut n = 0; let mut c = || { n += k.count_ones(); n }; c(); ck(c() == 4, 10);
    k.swap_bytes(); (k as f64).sqrt(); k.overflowing_mul(9); let (a, _) = k.overflowing_sub(4); ck(a == u32::MAX, 11);
    let mut s = 0u64; for i in 0..100u64 { s = s.rotate_left(i as u32 % 70) ^ i.wrapping_mul(0x9E3779B97F4A7C15).swap_bytes() ^ (i as f64).sqrt().to_bits(); } ck(s.count_ones() + s.count_zeros() == 64, 12);
    ck((1u8..5).map(|x| x.pow(2) as u32).sum::<u32>() == 30, 13); ck([3.5f32, -1.0, 2.0].iter().map(|x| x.abs()).sum::<f32>() == 6.5, 14);
}

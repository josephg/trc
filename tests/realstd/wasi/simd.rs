#![feature(portable_simd)]
// simd128 as instructions, by core::arch and core::simd; what has no instruction is done in Rust.
use core::{arch::wasm32::*, simd::prelude::*};
use std::hint::black_box as bb;

fn b(x: v128) -> [u8; 16] { unsafe { core::mem::transmute(x) } }
#[inline(never)]
fn lanes(x: v128, y: v128, n: u32) {
    println!("{:?} {:?}", b(i8x16_shuffle::<0, 17, 2, 19, 4, 21, 6, 23, 8, 25, 10, 27, 12, 29, 14, 31>(x, y)), b(u8x16_swizzle(x, y)));
    println!("{} {} {}", i8x16_extract_lane::<15>(x), u8x16_extract_lane::<15>(x), f64x2_extract_lane::<1>(f64x2_replace_lane::<1>(y, 2.5)));
    // By a number that is known, and by one that is not.
    println!("{:?} {:?} {:?}", b(i16x8_shr(x, 3)), b(i16x8_shr(x, n)), b(u64x2_shr(i64x2_shl(x, n), n + 1)));
    println!("{:?} {:?} {:?}", b(i8x16_narrow_i16x8(x, y)), b(i32x4_extmul_high_i16x8(x, y)), b(f64x2_convert_low_u32x4(x)));
    println!("{} {} {} {}", i32x4_bitmask(x), u8x16_all_true(y), v128_any_true(i32x4_eq(x, y)), i64x2_all_true(x));
    println!("{:?} {:?}", b(v128_bitselect(x, y, i32x4_splat(0xff00ff))), b(i32x4_trunc_sat_f32x4(f32x4(1e20, -2.5, f32::NAN, 7.9))));
}
#[inline(never)]
fn memory(p: &mut [u8]) { unsafe {
    let q = p.as_mut_ptr();
    let x = v128_load(q.add(1) as *const v128);
    v128_store(q.add(3) as *mut v128, i8x16_add(x, i16x8_load_extend_u8x8(q.add(5))));
    v128_store16_lane::<3>(x, q.add(30) as *mut u16);
    println!("{p:?} {:?}", b(v128_load32_splat(q.add(7) as *const u32)));
} }
fn main() {
    lanes(i8x16(1, -2, 3, 4, 5, 6, 7, 8, -9, 10, 11, 12, 13, 14, 15, -16), u8x16_splat(3), bb(5));
    memory(&mut (0..40).collect::<Vec<u8>>());
    let a = bb(f32x4::from_array([1.0, 2.5, -3.0, 4.0]));
    let m = a.simd_gt(f32x4::splat(1.5));
    println!("{:?} {:?} {} {} {}", a * a, m.select(a, -a), m.to_bitmask(), m.any(), m.all());
    let i = i16x8::splat(bb(3)) << i16x8::splat(bb(2));
    println!("{i:?} {} {:?}", i.reduce_sum(), bb(u8x32::splat(200)).cast::<i16>() + i16x32::splat(1));
}

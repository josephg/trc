// Constants of f32 and f64, by type and by module; a module with the name of a type.
use std::f64;
mod a { use std::f32::consts::{self, PI}; pub fn f() -> f32 { PI + consts::E } pub const X: f32 = std::f32::MAX; }
mod b { pub fn f() -> f64 { std::f64::consts::FRAC_PI_2 + core::f64::EPSILON } }
extern "C" { fn exit(c: i32) -> !; }
const T: [f64; 3] = [f64::MIN, f64::MAX, f64::MIN_POSITIVE];
fn ck(b: bool, c: i32) { if !b { unsafe { exit(c) } } }
fn bits(x: f64) -> u64 { unsafe { *(&x as *const f64 as *const u64) } }
fn b32(x: f32) -> u32 { unsafe { *(&x as *const f32 as *const u32) } }
fn main() {
    let x: f64 = f64::consts::PI; let y: f64 = f64::INFINITY;
    ck(bits(x) == 0x400921FB54442D18, 1); ck(bits(y) == 0x7ff << 52 && bits(f64::NEG_INFINITY) == 0xfff << 52, 2);
    ck(bits(T[0]) == !(1 << 52), 3); ck(bits(T[1]) == 0x7fefffffffffffff, 4); ck(bits(T[2]) == 1 << 52, 5); ck(bits(f64::EPSILON) == 0x3cb << 52, 6);
    ck(b32(f32::EPSILON) == 0x34000000 && b32(f32::MAX) == 0x7f7fffff && b32(f32::MIN) == 0xff7fffff && b32(f32::MIN_POSITIVE) == 0x800000, 7);
    ck(b32(a::X) == b32(f32::MAX) && a::f() > 5.85, 8); ck(b::f() > 1.57, 9); ck(bits(f64::NAN) == 0x7ff8 << 48 && b32(f32::NAN) == 0x7fc00000, 10);
    ck(f64::DIGITS == 15 && f32::MANTISSA_DIGITS == 24 && f64::RADIX == 2 && f32::MIN_EXP == -125 && f64::MAX_10_EXP == 308, 11);
    match y { f64::INFINITY => {} f64::NEG_INFINITY..=0.0 => ck(false, 12), _ => ck(false, 13) }
}

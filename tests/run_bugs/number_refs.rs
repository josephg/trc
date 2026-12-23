// Operators on numbers behind references whose type is found from the result, shifts that assign, the old modules of the integers.
use std::ops::ShlAssign;
fn f32s() -> f32 { let a: f32 = &1.5 + &2.0; let b: f32 = 0.5 * &4.0; let c: f32 = &9.0 / 2.0; a + b - c }
fn main() {
    assert!(f32s() == 1.0);
    let a: u8 = &1 << &3; let b: u8 = &7 + &0; assert!(a == 8 && b == 7);
    let mut x = 1u64; x <<= &2u32; let mut y = 5i32; y >>= &1; y <<= &1u8; assert!(y == 4 && x == 4);
    assert!(std::u8::MAX == 255 && ::std::i32::MIN == i32::MIN && core::usize::MAX == !0);
}

use std::ops::Shl; trait I: Copy + Shl<u8, Output = Self> + for<'a> Shl<&'a u8, Output = Self> + for<'a> std::ops::ShlAssign<&'a u8> {} impl I for i8 {} impl I for u64 {}
fn f<T: I>(x: T, mut y: T) -> T { y <<= &1u8; let _ = y; (x << 1u8) << &2u8 }
fn main() { println!("{} {}", f(1i8, 1), 3u64 << &1i8); let mut z = 4i32; z >>= &1u64; println!("{z}"); }

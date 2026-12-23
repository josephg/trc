// Several bounds of one trait that differ only in an argument that is still open, and all say the same of the result.
use std::ops::*;
trait Int: Copy + AddAssign + BitXor<Output = Self> + BitAndAssign + Shr<i32, Output = Self> + Shr<u32, Output = Self> + Shl<i32, Output = Self> + Shl<u32, Output = Self> + BitOr<Output = Self> {}
impl Int for u32 {} impl Int for u64 {}
trait Float { type Int: Int; const A: Self::Int; const B: Self::Int; const N: u32; }
impl Float for f32 { type Int = u32; const A: u32 = 12; const B: u32 = 16; const N: u32 = 3; } impl Float for f64 { type Int = u64; const A: u64 = 40; const B: u64 = 7; const N: u32 = 1; }
fn f<F: Float>(ix: F::Int) -> F::Int { let mut e = ix >> 1; e += (F::A ^ (F::B >> 1)) >> 1; e &= F::A | (F::B << 2) << F::N; e }
fn g<F: Float>(ix: F::Int) -> F::Int { let e = (ix << 1) >> 1; let n = e ^ e; n | ix }
trait Conv<T> { type Out; fn conv(&self, t: T) -> Self::Out; }
impl Conv<u8> for u16 { type Out = i64; fn conv(&self, t: u8) -> i64 { t as i64 } } impl Conv<i32> for u16 { type Out = i64; fn conv(&self, t: i32) -> i64 { -(t as i64) } }
fn h<T: Conv<u8, Out = i64> + Conv<i32, Out = i64>>(t: T) -> i64 { let x = t.conv(5); x }
fn main() { println!("{} {} {} {} {}", f::<f32>(500), f::<f64>(77), g::<f32>(9), g::<f64>(9), h(1u16)); }

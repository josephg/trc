use std::ops::*; trait Fl { type Int: In; const M: Self::Int; const S: Self::Int; } impl Fl for f32 { type Int = u32; const M: u32 = 0x70; const S: u32 = 0x80; }
trait In: Copy + AddAssign + BitXor<Output = Self> + Shr<u32, Output = Self> + Shr<i32, Output = Self> {} impl In for u32 {}
fn f<F: Fl>(mut e: F::Int) -> F::Int { e += (F::M ^ (F::S >> 1)) >> 1; let k = F::M ^ (F::S >> 1); let _ = k >> 2u32; e }
fn main() { println!("{}", f::<f32>(5)); }

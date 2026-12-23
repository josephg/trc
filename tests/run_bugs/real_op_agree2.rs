use std::ops::*; use std::fmt;
trait Min: Copy + fmt::Debug + BitOr<Output = Self> + Not<Output = Self> + Shl<u32, Output = Self> { type O: Min; type U: Min; const ZERO: Self; const ONE: Self; }
type Ot<I> = <I as Min>::O;
trait In: Min + fmt::Display + ShlAssign<i32> + ShlAssign<u32> + ShrAssign<u32> + ShrAssign<i32> + AddAssign + BitAndAssign + Sub<Output = Self> + Shl<i32, Output = Self> + Shl<u32, Output = Self> + Shr<i32, Output = Self> + Shr<u32, Output = Self> + BitXor<Output = Self> + BitAnd<Output = Self> + Ord { fn sg(self) -> Ot<Self::U>; }
impl Min for u32 { type O = i32; type U = u32; const ZERO: u32 = 0; const ONE: u32 = 1; } impl Min for i32 { type O = u32; type U = u32; const ZERO: i32 = 0; const ONE: i32 = 1; } impl In for u32 { fn sg(self) -> i32 { self as i32 } } impl In for i32 { fn sg(self) -> i32 { self } }
trait Fl { type Int: In<O = Self::S, U = Self::Int>; type S: In + Min<O = Self::Int, U = Self::Int> + Neg<Output = Self::S>; const M: Self::Int; const S_: Self::Int; const EB: u32; } impl Fl for f32 { type Int = u32; type S = i32; const M: u32 = 0x70; const S_: u32 = 0x80; const EB: u32 = 3; }
type It<F> = <F as Fl>::Int; trait HInt: In {} impl HInt for u32 {}
fn f<F: Fl>(ix: F::Int) -> F::Int where F::Int: HInt { let zero = It::<F>::ZERO; let one = It::<F>::ONE; let even = ix & (one << F::EB) != zero; let mut e = ix >> 1; e += (F::M ^ (F::S_ >> 1)) >> 1; e &= F::M; let m1 = (ix << F::EB) | F::S_; if even { m1 } else { e } }
fn main() { println!("{} {}", f::<f32>(5), f::<f32>(8)); }

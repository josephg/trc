//@ lib1.rs
pub trait Tr { type D; fn d() -> usize; } pub struct S;
impl Tr for S { #[cfg(not(any()))] type D = u32; #[cfg(any())] type D = NotThere; fn d() -> usize { std::mem::size_of::<Self::D>() } }
pub struct U; impl Tr for U { #[cfg(any())] type D = NotThere; #[cfg(all())] type D = u16; fn d() -> usize { std::mem::size_of::<Self::D>() } }
//@ main.rs: lib1
// Of the types that a `cfg` cuts out of an impl nothing counts, also where only the text of the library tells.
use lib1::*; fn main() { let a: <S as Tr>::D = 5; let b: <U as Tr>::D = 6; println!("{a} {b} {} {}", S::d(), U::d()); }
//@ expected
5 6 4 2

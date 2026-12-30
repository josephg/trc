trait B { const SIGN_MASK: u32; const Q: u8 = 1; } impl B for f32 { const SIGN_MASK: u32 = 7; }
mod m { pub struct T; impl T { const K: u32 = 1; pub(crate) const L: u32 = 2; fn f() -> u8 { 1 } } } trait Tr { const K: u32; fn f() -> u8; } impl Tr for m::T { const K: u32 = 9; fn f() -> u8 { 9 } }
fn main() { println!("{} {} {} {}", m::T::K, m::T::L, m::T::f(), f32::SIGN_MASK); let x = <f32>::SIGN_MASK; println!("{x}"); }

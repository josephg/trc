mod m { trait P { fn p(&self) -> u32; } impl P for u8 { fn p(&self) -> u32 { 1 } } pub fn f<T: Into2>(t: T) -> u32 { t.q() } pub trait Into2 { fn q(&self) -> u32; } impl<T: P> Into2 for T { fn q(&self) -> u32 { self.p() } } }
fn main() { m::f(1u8); }

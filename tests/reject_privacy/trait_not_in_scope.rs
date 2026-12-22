mod m { trait T { fn f(&self) -> u32 { 3 } } impl T for u8 {} pub fn g() -> u32 { 1u8.f() } } use m::*;
fn main() { g(); 1u8.f(); }

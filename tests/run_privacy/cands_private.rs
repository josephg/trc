mod m { pub struct S<T>(pub T); impl S<u8> { fn f(&self) -> u8 { 1 } pub fn g(&self) -> u8 { self.f() } } impl S<u16> { pub fn f(&self) -> u16 { 2 } } }
fn main() { m::S(1u16).f(); m::S(1u8).g(); }

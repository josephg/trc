mod m { pub fn f() -> u32 { let h = || S { a: 1 }.g(); h() } struct S { a: u32 } impl S { fn g(&self) -> u32 { self.a } } }
fn main() { m::f(); }

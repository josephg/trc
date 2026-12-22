mod m { mod n { pub struct S { pub a: u32 } impl S { pub fn f(&self) -> u32 { self.a } } } pub fn mk() -> n::S { n::S { a: 1 } } }
fn main() { let s = m::mk(); let _x = s.f() + s.a; }

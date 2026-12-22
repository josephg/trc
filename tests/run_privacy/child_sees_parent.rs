struct S { a: u32 }
impl S { fn p(&self) -> u32 { self.a } }
mod m { pub fn f(s: &super::S) -> u32 { s.a + s.p() + n::g(s) } mod n { pub fn g(s: &crate::S) -> u32 { let crate::S { a } = s; *a + super::super::S { a: 5 }.p() } } }
fn main() { m::f(&S { a: 1 }); }

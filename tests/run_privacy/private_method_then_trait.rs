mod m { pub struct S; impl S { fn f(&self) -> u32 { 1 } pub fn g(&self) { self.f(); } } }
trait T { fn f(&self) -> u32; } impl T for m::S { fn f(&self) -> u32 { 2 } }
fn main() { m::S.g(); assert!(m::S.f() == 2); assert!(m::S::f(&m::S) == 2); }

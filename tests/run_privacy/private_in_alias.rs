mod m { pub struct S; type A = S; pub type B = A; pub fn f(_a: A) {} }
fn main() { let b: m::B = m::S; m::f(b); }

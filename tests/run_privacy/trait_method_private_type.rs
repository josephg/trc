mod m { struct P; pub trait T { fn f(&self, p: P); } impl T for u8 { fn f(&self, _: P) {} } pub fn u() { 1u8.f(P) } }
fn main() { m::u(); }

mod m { pub struct S { a: u32 } impl S { pub fn new() -> S { S { a: 1 } } } }
fn main() { let f = |s: m::S| s.a; f(m::S::new()); }

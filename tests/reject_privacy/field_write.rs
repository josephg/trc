mod m { pub struct S { pub b: u32, a: u32 } impl S { pub fn new() -> S { S { a: 1, b: 2 } } } }
fn main() { let mut s = m::S::new(); s.b = 1; s.a = 3; }

mod m { pub struct S { a: u32 } impl S { pub fn new() -> S { S { a: 1 } } } }
fn main() { let s = m::S::new(); let _x = s.a; }

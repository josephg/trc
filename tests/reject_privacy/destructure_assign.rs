mod m { pub struct S { pub a: u32, b: u32 } impl S { pub fn new() -> S { S { a: 1, b: 2 } } } }
fn main() { let x; m::S { b: x, .. } = m::S::new(); let _y = x; }

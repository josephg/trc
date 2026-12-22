mod m { #[derive(Clone, Copy)] pub struct S { pub a: u32, b: u32 } impl S { pub fn new() -> S { S { a: 1, b: 2 } } } }
fn main() { let _s = m::S { a: 1, ..m::S::new() }; }

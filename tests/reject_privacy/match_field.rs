mod m { pub struct S { b: u32 } impl S { pub fn new() -> S { S { b: 2 } } } }
fn main() { match m::S::new() { m::S { b: 2 } => {} _ => {} } }

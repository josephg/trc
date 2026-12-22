mod m { pub struct S { a: u32 } impl S { pub fn new() -> S { S { a: 1 } } } }
fn f(s: &m::S) -> u32 { s.a }
fn main() { f(&m::S::new()); }

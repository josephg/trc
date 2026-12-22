mod m { pub struct S { a: u32 } #[allow(non_snake_case)] pub fn S(a: u32) -> S { S { a } } impl S { pub fn a(&self) -> u32 { self.a } } }
use m::S;
fn main() { S(1).a(); }

mod m { pub struct S { len: u32 } impl S { pub fn new() -> S { S { len: 1 } } pub fn len(&self) -> u32 { self.len } } }
fn main() { m::S::new().len(); }

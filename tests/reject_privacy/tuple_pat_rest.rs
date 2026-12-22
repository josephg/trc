mod m { pub struct S(pub u32, u32); impl S { pub fn new() -> S { S(1, 2) } } }
fn main() { let m::S(_a, ..) = m::S::new(); }

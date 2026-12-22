mod m { pub struct S(pub u32, u32); impl S { pub fn new() -> S { S(1, 2) } } }
fn main() { let s = m::S::new(); let _y = s.0; let _x = s.1; }

mod m { pub struct S { a: u32 } impl S { pub fn n() -> S { S { a: 1 } } } pub fn w() {} }
fn main() { let s = m::S::n(); let m::S { .. } = s; }

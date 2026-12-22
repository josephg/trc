mod m { pub struct S(pub u32, u32); impl S { pub fn n() -> S { S(1, 2) } } }
use m::S;
fn main() { let s: S = S::n(); let _ = s.0; }

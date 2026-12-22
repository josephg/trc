mod m { pub struct S; impl S { const C: u32 = 1; } }
fn main() { let _c = m::S::C; }

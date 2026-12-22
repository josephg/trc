mod m { pub struct S { a: u32 } impl S { pub fn new() -> S { S { a: 1 } } } #[macro_export] macro_rules! get { ($s:expr) => { $s.a } } }
fn main() { let s = m::S::new(); let _x = get!(s); }

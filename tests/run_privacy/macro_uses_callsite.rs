mod m { pub struct S { a: u32 } impl S { pub fn new() -> S { S { a: 1 } } } macro_rules! get { ($s:expr) => { $s.a } } pub fn g() -> u32 { get!(S::new()) } }
fn main() { m::g(); }

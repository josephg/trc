mod m { pub mod n { pub struct S(pub(super) u32); } pub fn f() -> n::S { n::S(1) } }
fn main() { let _s = m::n::S(1); }

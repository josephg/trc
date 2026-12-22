mod a { pub mod b { pub mod c { pub(in crate::a) struct S { pub(in crate::a) x: u32, pub(super) y: u32 } impl S { pub(in crate::a::b) fn new() -> S { S { x: 1, y: 2 } } } } pub(in crate::a) fn mk() -> c::S { let mut s = c::S::new(); s.y += 1; s } } pub fn g() -> u32 { b::mk().x } }
fn main() { a::g(); }

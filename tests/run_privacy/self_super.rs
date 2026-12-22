mod a { pub mod b { pub fn f() -> u32 { self::super::g() + self::super::super::h() } } fn g() -> u32 { 1 } }
fn h() -> u32 { 2 }
fn main() { a::b::f(); }

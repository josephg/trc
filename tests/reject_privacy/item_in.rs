mod a { pub mod b { pub(in crate::a) fn f() {} } pub fn g() { b::f() } }
fn main() { a::g(); a::b::f(); }

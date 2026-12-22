mod a { fn f() {} }
mod b { pub fn g() { super::a::f() } }
fn main() { b::g(); }

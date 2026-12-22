// E0603: an import through a private module
mod a { mod b { pub fn f() {} } pub fn g() { b::f() } }
use a::b::f; //~
fn main() { a::g(); f(); }

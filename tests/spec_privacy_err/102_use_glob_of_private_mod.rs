// E0603: a glob import of a private module
mod a { mod b { pub fn f() {} } pub fn g() { b::f() } }
use a::b::*; //~
fn main() { a::g(); }

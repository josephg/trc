// E0603: an import of a private import
mod a { pub fn f() {} }
mod b { use crate::a::f; pub fn g() { f() } }
use b::f; //~
fn main() { b::g(); f(); }

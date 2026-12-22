// E0603: an import of a private fn
mod a { fn f() {} pub fn g() { f() } }
use a::f; //~
fn main() { a::g(); f(); }

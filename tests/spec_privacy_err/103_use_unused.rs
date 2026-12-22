// E0603: an import of a private fn that nobody uses
mod a { fn f() {} pub fn g() { f() } }
use a::f as _unused; //~
fn main() { a::g(); }

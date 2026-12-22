// E0603: an import of a private trait
mod a { trait T { fn f(&self) {} } impl T for i32 {} pub fn g() { 1i32.f() } }
use a::T; //~
fn main() { a::g(); }

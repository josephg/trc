// E0603: an impl of a private trait
mod a { trait T {} impl T for i32 {} pub fn g() { h(1i32) } fn h<X: T>(_: X) {} }
struct S;
impl a::T for S {} //~
fn main() { a::g(); let _s = S; }

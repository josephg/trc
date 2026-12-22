// E0603: a private trait as a bound
mod a { trait T {} impl T for i32 {} pub fn g() { h(1i32) } fn h<X: T>(_: X) {} }
fn f<X: a::T>(_: X) {} //~
fn main() { a::g(); }

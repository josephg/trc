// E0603: a private struct as a type
mod a { struct S; pub fn g() { let _s = S; } }
fn f(_: a::S) {} //~
fn main() { a::g(); }

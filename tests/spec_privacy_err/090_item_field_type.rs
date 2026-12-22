// E0603: a private type as the type of a field
mod a { struct S; pub fn g() { let _s = S; } }
struct T { s: a::S } //~
fn main() { a::g(); }

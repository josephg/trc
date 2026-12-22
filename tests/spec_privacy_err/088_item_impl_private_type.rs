// E0603: an impl for a private type
mod a { struct S; pub fn g() { let _s = S; } }
impl a::S { fn f() {} } //~
fn main() { a::g(); }

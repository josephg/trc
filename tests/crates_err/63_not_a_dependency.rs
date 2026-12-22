// E0433: a crate that only another crate names
//@ a.rs
pub fn f() {}
//@ b.rs: a
pub fn g() { a::f(); }
//@ main.rs: b
fn main() { b::g(); a::f(); } //~

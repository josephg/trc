// E0425: the second library is wrong
//@ a.rs
pub fn f() {}
//@ b/lib.rs: a ; --crate-name b
mod x;
//@ b/x.rs
pub fn g() { a::f(); a::g(); } //~
//@ main.rs: b
fn main() {}

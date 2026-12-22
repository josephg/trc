// E0259: two crates of one name
//@ a.rs
pub fn f() {}
//@ b.rs
pub fn f() {}
//@ main.rs: a b
extern crate a as x;
extern crate b as x; //~
fn main() { x::f(); }

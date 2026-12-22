// E0252: the same item imported twice
//@ a.rs
pub fn f() {}
//@ main.rs: a
use a::f;
use a::f; //~
fn main() { f(); }

// E0433: the same, where a macro of that crate is used
//@ a.rs
pub fn f() {}
//@ b.rs: a
#[macro_export] macro_rules! m { () => { a::f() } }
//@ main.rs: b
fn main() { b::m!(); } //~

// error: an empty list
//@ a.rs
#[macro_export] macro_rules! one { () => { 1 } }
//@ main.rs: a
#[macro_use()] extern crate a;
fn main() { one!(); } //~

// E0469: no such macro
//@ a.rs
#[macro_export] macro_rules! one { () => { 1 } }
//@ main.rs: a
#[macro_use(one, three)] extern crate a; //~
fn main() { one!(); }

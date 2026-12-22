// error: a macro that is not in the list of `macro_use`
//@ a.rs
#[macro_export] macro_rules! one { () => { 1 } }
#[macro_export] macro_rules! two { () => { 2 } }
//@ main.rs: a
#[macro_use(one)] extern crate a;
fn main() { one!(); two!(); } //~

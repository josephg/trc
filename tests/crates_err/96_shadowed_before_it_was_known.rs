// E0659: `#[macro_use] extern crate` from a macro gives the macro that makes another `bar`, after the call was read
//@ a.rs
#[macro_export] macro_rules! define { ($i:ident) => { macro_rules! $i { () => {} } } }
//@ main.rs: a
macro_rules! bar { () => {} }
define!(bar);
bar!(); //~
macro_rules! m { () => { #[macro_use] extern crate a; } }
m!();
fn main() {}

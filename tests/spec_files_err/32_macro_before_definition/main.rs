// -: a macro defined after `mod a;` is not known in a.rs
mod a;
macro_rules! m { () => { 1 } }
fn main() { let _x = m!(); }

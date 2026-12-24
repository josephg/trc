#![feature(macro_metavar_expr_concat)]
macro_rules! m { ($x:ident) => { let ${concat(a, $x)} = 1; } } //~ ERROR does not support raw identifiers
fn main() { m!(b); m!(r#c); }

#![feature(decl_macro, macro_metavar_expr, macro_metavar_expr_concat, rustc_attrs)]
macro_rules! m { ($x:literal) => { let ${concat(a, $x)} = 1; } }
fn main() { m!(1.5); }

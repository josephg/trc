#![feature(decl_macro, macro_metavar_expr, macro_metavar_expr_concat, rustc_attrs)]
macro_rules! m { ($x:ident) => { let ${concat("1", $x)} = 1; } }
fn main() { m!(a); }

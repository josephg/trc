#![feature(decl_macro, macro_metavar_expr, macro_metavar_expr_concat, rustc_attrs)]
macro m() { let x = 1; }
fn main() { m!(); x; }

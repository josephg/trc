#![feature(decl_macro, macro_metavar_expr, macro_metavar_expr_concat, rustc_attrs)]
macro m() { x }
fn main() { let x = 1; m!(); }

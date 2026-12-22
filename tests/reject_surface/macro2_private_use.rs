#![feature(decl_macro, macro_metavar_expr, macro_metavar_expr_concat, rustc_attrs)]
mod a { macro m() { 1 } }
use a::m;
fn main() { m!(); }

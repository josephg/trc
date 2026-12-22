#![feature(decl_macro, macro_metavar_expr, macro_metavar_expr_concat, rustc_attrs)]
macro_rules! m { () => { 1 }, (a) => { 2 } }
fn main() {}

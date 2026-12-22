#![feature(decl_macro, macro_metavar_expr, macro_metavar_expr_concat, rustc_attrs)]
macro_rules! m { ($$ $a:ident) => {} }
fn main() {}

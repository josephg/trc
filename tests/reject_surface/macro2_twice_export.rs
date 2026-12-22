#![feature(decl_macro, macro_metavar_expr, macro_metavar_expr_concat, rustc_attrs)]
#[macro_export] macro_rules! m { () => {} } pub macro m() {}
fn main() {}

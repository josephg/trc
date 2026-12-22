#![feature(decl_macro, macro_metavar_expr, macro_metavar_expr_concat, rustc_attrs)]
mod a { pub macro m() { f() } }
fn f() {}
fn main() { a::m!(); }

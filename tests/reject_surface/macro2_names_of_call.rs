#![feature(decl_macro, macro_metavar_expr, macro_metavar_expr_concat, rustc_attrs)]
mod a { pub fn f() -> i32 { 1 } pub macro m($e:expr) { $e } }
fn main() { a::m!(f()); }

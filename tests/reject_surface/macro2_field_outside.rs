#![feature(decl_macro, macro_metavar_expr, macro_metavar_expr_concat, rustc_attrs)]
mod a { pub struct S { x: i32 } pub macro m($e:expr) { $e } }
fn main() { let s: a::S = todo(); a::m!(s.x); }
fn todo() -> a::S { loop {} }

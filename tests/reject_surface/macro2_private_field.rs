#![feature(decl_macro, macro_metavar_expr, macro_metavar_expr_concat, rustc_attrs)]
mod a { pub struct S { x: i32 } pub fn s() -> S { S { x: 1 } } pub macro m($s:expr, $x:ident) { $s.$x } }
fn main() { a::m!(a::s(), x); }

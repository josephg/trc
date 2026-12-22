#![feature(decl_macro, macro_metavar_expr, macro_metavar_expr_concat, rustc_attrs)]
macro_rules! m { ($($x:tt)*) => { [$(${ignore($x)} ${index(1)}),*] } }
fn main() { m!(a); }

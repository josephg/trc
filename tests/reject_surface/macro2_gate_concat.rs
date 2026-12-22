#![feature(macro_metavar_expr)]
macro_rules! m { ($x:ident) => { ${concat($x, a)} } }
fn main() {}

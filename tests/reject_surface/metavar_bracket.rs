macro_rules! m { ($($i:ident),*) => { $[count($i)] } } //~ ERROR expected `(` or `{`, found `[`
fn main() {}

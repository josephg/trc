// A lone `_` is no suffix, also where nothing looks at the literal.
macro_rules! m { ($($t:tt)*) => {} }
fn main() { m!(br#"a"#_); }

// rustc: error: macro expansion ignores `{` and any tokens following
struct S; macro_rules! m { ($p:path) => { $p {} }; } fn main() { let _x = m!(S); }

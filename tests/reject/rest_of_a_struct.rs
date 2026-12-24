// A struct pattern wants the `..` itself, not a pattern.
struct S { x: i32, y: i32 }
macro_rules! m { ($p:pat) => { let S { x, $p } = S { x: 1, y: 2 }; } }
fn main() { m!(..); }

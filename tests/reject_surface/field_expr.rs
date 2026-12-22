struct S { a: u8 }
macro_rules! m { ($s:expr, $f:expr) => { $s.$f } }
fn main() { m!(S { a: 1 }, a); }

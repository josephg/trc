// rustc: error[E0308]: mismatched types
fn main() { let a: (i64, _) = (3u8, 4); }

// rustc: error[E0308]: mismatched types
fn main() { let mut a: (u8, _) = (3, 4); a = (5, true); }

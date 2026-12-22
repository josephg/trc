// rustc: error[E0308]: mismatched types
fn main() { let (mut a, mut b) = (1u8, 2u8); (a, b) = (1, true); }

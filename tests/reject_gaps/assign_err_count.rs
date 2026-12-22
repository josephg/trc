// rustc: error[E0308]: mismatched types
fn main() { let (mut a, mut b) = (1, 2); (a, b) = (1, 2, 3); }

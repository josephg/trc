// rustc: error: `..` can only be used once per tuple pattern
fn main() { let mut x = 1; (.., x, ..) = (1, 2, 3); }

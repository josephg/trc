// rustc: error[E0368]: binary assignment operation `+=` cannot be applied to type `({integer}, {integer})`
fn main() { let (mut a, mut b) = (1, 2); (a, b) += (1, 2); }

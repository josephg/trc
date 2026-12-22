// rustc: error[E0527]: pattern requires 2 elements but array has 3
fn main() { let (mut a, mut b) = (1, 2); [a, b] = [1, 2, 3]; }

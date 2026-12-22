// rustc: error[E0070]: invalid left-hand side of assignment
fn main() { let mut a = 1; (a, 3) = (1, 2); }

// rustc: error[E0070]: invalid left-hand side of assignment
fn f(x: u8) -> u8 { 3 } fn main() { let mut x = 1; f(x) = 3; }

// rustc: error[E0070]: invalid left-hand side of assignment
fn f() -> (u8, u8) { (1, 2) } fn main() { let mut a = 1; (a, f()) = (1, 2); }

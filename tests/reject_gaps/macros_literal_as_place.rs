// rustc: error[E0070]: invalid left-hand side of assignment
macro_rules! set { ($p:expr, $v:expr) => { $p = $v; }; } fn main() { let mut a = 0; set!((a, 3), (1, 2)); }

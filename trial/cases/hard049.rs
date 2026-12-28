use lab::*; #[derive(Clone, Copy)] struct P { x: i32 }
fn two(a: P, b: i32) -> i32 { a.x * 10 + b }
fn main() { let mut p = P { x: 1 }; show!(two(p, { p.x = 9; p.x })); }

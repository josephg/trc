// rustc: error[E0025]: field `x` bound multiple times in the pattern
struct S { x: u8, y: u8 } fn main() { let mut x = 1; S { x, x, .. } = S { x: 1, y: 2 }; }

// rustc: error[E0027]: pattern does not mention field `y`
struct S { x: u8, y: u8 } fn main() { let mut x = 1; S { x } = S { x: 1, y: 2 }; }

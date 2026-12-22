// rustc: error[E0308]: mismatched types
struct S { x: u8, y: u8 } struct T { x: u8, y: u8 } fn main() { let mut x = 1; let mut y = 2; S { x, y } = T { x: 1, y: 2 }; }

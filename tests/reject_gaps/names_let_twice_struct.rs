// rustc: error[E0416]: identifier `x` is bound more than once in the same pattern
struct S { x: u8, y: u8 } fn main() { let S { x, y: x } = S { x: 1, y: 2 }; }

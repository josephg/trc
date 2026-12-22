// rustc: error: functional record updates are not allowed in destructuring assignments
struct S { x: u8, y: u8 } fn main() { let mut x = 1; S { x, ..S { x: 1, y: 2 } } = S { x: 1, y: 2 }; }

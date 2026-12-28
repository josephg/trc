use lab::*; struct S { a: u8, b: String } struct T3(u8, u8, u8);
fn main() { let mut s = S { a: 1, b: String::from("q") }; let (mut x, mut y); (x, y) = (1, 2); (y, x) = (x, y); [s.a, _] = [x + y, 9]; S { b: s.b, .. } = S { a: 0, b: String::from("w") }; let mut z = 0; T3(x, .., z) = T3(7, 8, 9); show!(x, y, z, s.a, s.b); }

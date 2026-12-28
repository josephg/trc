use lab::*; struct T3(u8, u8, u8); struct S { a: u8, b: String }
fn a() { let mut s = S { a: 1, b: String::from("q") }; [s.a, _] = [3, 9]; show!(s.a, s.b); }
fn b() { let (mut x, mut z) = (0, 0); T3(x, .., z) = T3(7, 8, 9); show!(x, z); }
fn c() { let (mut x, mut y); (x, y) = (1, 2); (y, x) = (x, y); show!(x, y); }
fn d() { let mut s = S { a: 1, b: String::from("q") }; S { b: s.b, .. } = S { a: 0, b: String::from("w") }; show!(s.a, s.b); }
fn main() { a(); b(); c(); d(); }

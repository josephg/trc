use lab::*; struct S { a: u8, b: u8 }
fn p(n: u8) -> u8 { show!(n); n }
fn main() { let s = S { b: p(1), a: p(2) }; show!(s.a, s.b); }

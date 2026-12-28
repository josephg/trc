use lab::*; fn p(n: u8) -> u8 { show!(n); n }
fn f(a: u8, b: u8, c: u8) -> u8 { a * b + c }
fn main() { show!(f(p(1), p(2), p(3))); }

use lab::*; fn f(c: char) -> u8 { match c { 'a'..='f' => 1, 'x' | 'y' => 2, _ => 3 } }
fn g(n: i32) -> u8 { match n { -5..=-1 => 0, 0 => 1, 1..=9 => 2, _ => 3 } }
fn main() { show!(f('b'), f('y'), f('z'), g(-3), g(0), g(4), g(10)); }

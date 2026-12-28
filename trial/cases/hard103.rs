use lab::*; fn f(n: u8) -> u8 { match n { x @ 1..=3 => x * 10, x @ (7 | 8) => x, _ => 0 } }
fn main() { show!(f(2), f(8), f(5)); }

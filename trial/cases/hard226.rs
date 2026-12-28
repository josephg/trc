use lab::*; fn f(t: (u8, u8)) -> u8 { match t { (x, _) | (_, x) if x > 2 => x, _ => 0 } }
fn main() { show!(f((1, 5)), f((3, 1)), f((1, 1))); }

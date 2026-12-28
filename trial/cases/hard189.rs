use lab::*; fn f(n: u8) -> u8 { let x: u8 = n + if n > 3 { return 0 } else { 1 }; x }
fn main() { show!(f(1), f(4)); }

use lab::*; fn p(n: u8) -> u8 { show!(n); n }
fn main() { let x = p(200) + p(100); show!(x); }

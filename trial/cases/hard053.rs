use lab::*; fn p(n: u8) -> u8 { show!(n); n }
fn main() { let a = [p(3), p(2), p(1)]; let t = (p(5), p(4)); show!(a[0], t.1); }

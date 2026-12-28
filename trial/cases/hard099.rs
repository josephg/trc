use lab::*; fn p(n: u8) -> bool { show!(n); n > 1 }
fn main() { let r = match 5 { _ if p(0) => 1, 5 if p(1) => 2, 4 | 5 if p(2) => 3, _ => 4 }; show!(r); }

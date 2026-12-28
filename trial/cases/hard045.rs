use lab::*; fn p(n: u8) -> usize { show!(n); 0 }
fn main() { let mut a = [0, 0]; let mut b = 0; (a[p(1)], b) = (p(2) + 5, p(3) + 6); show!(a[0], b); }

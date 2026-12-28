use lab::*; fn p(n: usize) -> usize { show!(n); n }
fn main() { let mut a = [1, 2]; a[p(5)] = p(6); show!(a[0]); }

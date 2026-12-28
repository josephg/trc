use lab::*; fn p(n: usize) -> usize { show!(n); n }
fn main() { let mut v = Vec::new(); v.push(1); let r = v[p(5)] + p(6); show!(r); }

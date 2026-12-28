use lab::*; fn p(n: usize) -> usize { show!(n); n }
fn main() { let mut v = Vec::new(); v.push(0); v.push(0); let o = Some(4); v[p(1)] = match o { Some(x) if x > 3 => { v[0] = 9; x } _ => 0 }; show!(v); }

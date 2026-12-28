use lab::*; struct S { v: Vec<(u8, u8)> }
fn main() { let mut s = S { v: Vec::new() }; s.v.push((1, 2)); let r = &mut s.v[0]; r.1 = 5; (*r).0 += 1; let p = &mut r.0; *p *= 3; show!(s.v[0].0, s.v[0].1); }

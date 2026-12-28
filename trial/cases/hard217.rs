use lab::*; struct S { v: Vec<(u8, String)> }
fn main() { let mut s = S { v: Vec::new() }; s.v.push((1, String::from("a"))); let mut f = |c| s.v[0].1.push(c); f('b'); f('c'); show!(s.v[0].1); }

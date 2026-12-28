use lab::*; fn main() { let mut v = Vec::new(); v.push(1); v.push(v.len()); v.push(v[0] + v[1]); show!(v); }

use lab::*; fn main() { let v = { let mut v: Vec<_> = Vec::new(); v.push((1u8, 'a')); v }; let (n, c): (_, char) = v[0]; show!(n, c); }

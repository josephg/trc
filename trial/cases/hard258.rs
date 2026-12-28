use lab::*; fn main() { let mut v = Vec::new(); v.push(1usize); v.push(v.len()); v.insert(v[0], v[1] + 5); let n = v.len(); v[n - 1] += n; show!(v); }

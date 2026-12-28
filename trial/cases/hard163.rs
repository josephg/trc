use lab::*; fn main() { let mut v = Vec::new(); v.push(Vec::new()); v[0].push(1); v[0][0] += 4; let n = v[0][0]; let r = &mut v[0]; r[0] = n + 1; show!(v[0][0], v[0].len()); }

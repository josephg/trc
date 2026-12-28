use lab::*; fn len(v: &Vec<u8>) -> usize { v.len() }
fn main() { let mut v = Vec::new(); v.push(1); let m = &mut v; let n = len(m); m.push(2); show!(n, len(m)); }

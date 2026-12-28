use lab::*; fn add(v: &mut Vec<u8>) { v.push(1) }
fn twice(v: &mut Vec<u8>) { add(v); add(v); }
fn main() { let mut v = Vec::new(); twice(&mut v); show!(v.len()); }

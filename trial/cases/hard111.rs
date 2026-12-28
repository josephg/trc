use lab::*; fn main() { let mut v = Vec::new(); v.push(1); v.push(2); while let Some(x) = v.pop() { show!(x); } show!(v.len()); }

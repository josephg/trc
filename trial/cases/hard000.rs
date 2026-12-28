use lab::*; fn main() { let mut v = Vec::new(); let e = v.is_empty(); v.push(3u8); show!(e, v[0], v.len()); }

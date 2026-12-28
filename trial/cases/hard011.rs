use lab::*; fn main() { let mut a = Vec::new(); let mut b = Vec::new(); let mut c = Vec::new(); c.push(1u8); b.push(c.len()); a.push(b.len() as i64); show!(a, b, c); }

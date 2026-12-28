use lab::*; fn inc(x: u8) -> u8 { x + 1 }
fn main() { let v: Vec<u8> = (1..4).map(inc).collect(); show!(v); let o = Some(3).map(Some); show!(o.is_some()); }

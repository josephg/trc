use lab::*; fn main() { for i in 0..2 { let mut p = 1; let q = 2; let r = match i { 0 => &mut p, _ => &q }; show!(*r); } }

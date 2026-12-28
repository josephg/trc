use lab::*; fn main() { let mut s = 0; for i in 0..3 { if i == 1 { s += 10 } s += 1 } show!(s); if s > 5 { show!("big") } }

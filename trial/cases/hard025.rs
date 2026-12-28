use lab::*; fn main() { let n = 5; let r = &n; let s: &u16 = r; show!(*s, *r + 1); }

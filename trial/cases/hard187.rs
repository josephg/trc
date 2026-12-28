use lab::*; fn main() { let mut n = 0; let r = loop { n += 1; if n * n > 50 { break n } }; show!(r); }

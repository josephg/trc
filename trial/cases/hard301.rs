use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut n = 0; let d = loop { let x = D(n); n += 1; if n == 3 { break x } }; show!(d.0); let e = loop { break D(9) }; show!(e.0); }

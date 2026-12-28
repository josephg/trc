use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let d; let mut n = 0; loop { n += 1; if n == 3 { d = D(n); break } let _t = D(100 + n); } show!(d.0); }

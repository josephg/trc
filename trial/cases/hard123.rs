use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut d = D(1); show!(d.0); d = D(2); show!("set"); d = D(3); show!(d.0); }

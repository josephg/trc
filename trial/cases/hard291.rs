use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut d = D(1); let mut f = || { d = D(d.0 + 1); show!("set"); }; f(); f(); show!(d.0); }

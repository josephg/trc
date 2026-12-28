use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut p = (D(1), D(2)); drop(p.0); show!("gone"); p.0 = D(3); show!(p.0.0); drop(p); show!("end"); }

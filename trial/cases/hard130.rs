use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut t = (D(1), D(2)); drop(t.0); t.0 = D(3); show!("end"); }

use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let r = D(1).0 == 1 && D(2).0 == 2 || D(3).0 == 3; show!(r); }

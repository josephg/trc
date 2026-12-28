use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let ref a = D(1); let (ref b, _) = (D(2), D(3)); show!(a.0, b.0); }

use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut v = Vec::new(); v.push(D(1)); v.push(D(2)); let b = Box::new(D(3)); v[0] = D(4); show!("set"); let d = *b; show!(d.0); }

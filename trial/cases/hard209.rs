use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut v = Vec::new(); v.push(D(1)); v.push(D(2)); v.push(D(3)); for d in v { if d.0 == 2 { break } show!(d.0); } show!("end"); }

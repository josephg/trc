use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut v = vec![D(1), D(2), D(3)]; let x = v.remove(1); show!(x.0); v[0] = D(4); show!("set"); v.push(x); for d in v { if d.0 == 3 { break } show!(d.0); } show!("end"); }

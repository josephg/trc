use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn next(d: D) -> D { show!("next"); D(d.0 + 1) }
fn main() { let mut d = D(1); d = next(d); d = { let e = next(d); show!(e.0); e }; let mut v = vec![D(10)]; v[0] = D(v[0].0 + 1); show!(d.0, v[0].0); }

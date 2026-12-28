use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
struct O { n: u8, a: D, b: Option<D> } impl Drop for O { fn drop(&mut self) { show!("outer", self.n); self.b = None; show!("none"); } }
fn main() { let mut o = O { n: 1, a: D(2), b: Some(D(3)) }; o.a = D(4); let r = o.b.replace(D(5)); show!(r.is_some()); }

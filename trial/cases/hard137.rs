use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
struct R<'a> { r: &'a D }
fn main() { let r = &D(1); let s = R { r: &D(2) }; let t = (&D(3), 4); show!(r.0, s.r.0, t.0.0); }

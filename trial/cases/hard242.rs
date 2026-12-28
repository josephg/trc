use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
impl D { fn opt(&self, b: bool) -> Option<D> { if b { Some(D(self.0 + 1)) } else { None } } }
fn f(b: bool) { let Some(d) = D(1).opt(b) else { show!("none"); return }; show!(d.0); }
fn main() { f(true); f(false); }

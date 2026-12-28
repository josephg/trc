use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
impl D { fn get(&self) -> Option<u8> { if self.0 > 1 { Some(self.0) } else { None } } }
fn f(a: u8, b: u8) { if let Some(x) = D(a).get() && x < 10 && let Some(y) = D(b).get() { show!("both", x, y) } else { show!("else") } show!("after"); }
fn main() { f(2, 3); f(1, 3); f(2, 1); f(20, 3); }

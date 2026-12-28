use lab::*; struct G<T: Show>(T); impl<T: Show> Drop for G<T> { fn drop(&mut self) { show!("drop", self.0); } }
fn f<T: Show>(t: T, b: bool) { let g = G(t); if b { return } show!("go"); let _h = g; }
fn main() { f(1u8, true); f("s", false); }

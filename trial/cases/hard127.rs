use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn f(b: bool) { let d; if b { d = D(1); show!(d.0); } show!("end"); }
fn main() { f(true); f(false); }

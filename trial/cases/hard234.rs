use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn f(b: bool) { let d; let e; if b { d = D(1); show!(d.0) } else { e = D(2); show!(e.0) } show!("end"); }
fn main() { f(true); f(false); }

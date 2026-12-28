use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn f(b: bool) { let t = (D(1), (D(2), D(3))); if b { drop((t.1).0); } show!("end"); }
fn main() { f(true); f(false); }

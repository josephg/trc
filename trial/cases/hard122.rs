use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn f(b: bool) { let d = D(1); if b { drop(d); show!("moved"); } show!("end"); }
fn main() { f(true); f(false); }

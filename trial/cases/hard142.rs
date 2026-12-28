use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let d = D(1); let _ = d; show!("a"); let _ = D(2); show!("b"); let _x = d; show!("end"); }

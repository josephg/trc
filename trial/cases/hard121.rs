use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let _a = D(1); let _b = D(2); { let _c = D(3); } show!("end"); }

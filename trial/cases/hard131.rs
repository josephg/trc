use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { for i in 0..4 { let _d = D(i); if i == 1 { continue } let _e = D(10 + i); if i == 2 { break } show!("body"); } show!("end"); }

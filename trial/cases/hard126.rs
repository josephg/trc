use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut d; let mut k = 0; loop { d = D([1, 2, 3][k]); if k == 1 { drop(d) } k += 1; if k == 3 { break } } show!("end"); }

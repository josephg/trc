use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut x; let mut i = 0; x = D(0); loop { x = D(10 + i); i += 1; if i == 2 { drop(x) } else if i == 4 { break } } show!("end"); }

use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut p = (D(1), D(2)); let mut n = 0; while n < 3 { drop(p.1); p.1 = D(10 + n); if n == 1 { p.0 = D(20) } n += 1; } show!("end"); }

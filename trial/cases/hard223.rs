use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut d = D(0); 'o: for i in 1..4 { for j in 0..3 { if i == 2 && j == 1 { continue 'o } if j == 1 { d = D(i * 10 + j) } if i == 3 { drop(d); break 'o } } show!(d.0); } show!("end"); }

use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut v = Vec::new(); for i in 0..5 { let d = D(i); if i == 3 { let x = v.len() - 4; show!(x); } v.push(d); } }

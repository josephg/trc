use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
impl D { fn less(&self) -> Option<u8> { if self.0 > 0 { Some(self.0 - 1) } else { None } } }
fn main() { let mut n = 2; while let Some(x) = D(n).less() { show!(x); n = x; } show!("end"); }

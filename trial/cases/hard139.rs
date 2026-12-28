use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
impl D { fn get(&self) -> Option<u8> { if self.0 == 1 { Some(1) } else { None } } }
fn f(n: u8) { if let Some(_) = D(n).get() { show!("some"); } else { show!("else"); } show!("end"); }
fn main() { f(1); f(2); }

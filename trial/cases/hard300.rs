use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
impl D { fn list(&self) -> Vec<u8> { vec![self.0, self.0 + 1] } }
fn main() { for x in D(1).list() { show!(x) } show!("end"); for (i, x) in vec![D(5), D(6)].iter().enumerate() { show!(i, x.0) } show!("after"); }

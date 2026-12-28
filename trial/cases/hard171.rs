use lab::*; trait T {} struct D(u8); impl T for D {} impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn main() { let mut b: Box<dyn T> = Box::new(D(1)); show!("a"); b = Box::new(D(2)); show!("b"); let _ = &b; }

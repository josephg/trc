use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
impl D { fn sub(&self, n: u8) -> u8 { self.0 - n } }
fn main() { let _k = D(9); let x = match D(3).sub(1) { 2 => D(4).sub(D(5).sub(0)), _ => 0 }; show!(x); }

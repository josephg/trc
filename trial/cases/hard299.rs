use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
impl D { fn n(&self) -> u8 { self.0 } }
fn main() { for i in 0..3 { let r = match i { x if D(x).n() == 0 => D(10).n(), 1 => { D(11).n() } _ => D(12).n() + D(13).n() }; show!(r); } }

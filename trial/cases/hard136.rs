use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
impl D { fn get(&self) -> u8 { self.0 } }
fn main() { let x = D(1).get() + D(2).get(); show!(x); D(3).get(); show!("end"); }

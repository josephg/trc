use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
impl D { fn get(&self) -> u8 { self.0 } }
fn main() { let x = match D(3).get() { 3 => { show!("arm"); 1 } _ => 0 }; show!(x); match D(4).get() { _ => show!("arm") } show!("end"); }

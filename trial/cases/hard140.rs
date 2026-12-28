use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
impl D { fn get(&self) -> u8 { self.0 } }
fn f() -> u8 { let _a = D(1); D(2).get() }
fn main() { show!(f()); let x = { let _b = D(3); D(4).get() }; show!(x); }

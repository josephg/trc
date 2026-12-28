use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
impl D { fn get(&self) -> u8 { self.0 } } fn boom() -> D { panic!("x") }
struct P { c: D, b: u8, a: D }
fn main() { let p = P { c: D(1), b: D(2).get(), a: boom() }; show!(p.b); }

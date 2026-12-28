use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn f(n: u8) -> u8 { let _a = D(1); if n == 0 { let _b = D(2); return 7 } let c = D(3); c.0 }
fn main() { show!(f(0)); show!(f(1)); }

use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn f(n: u8) -> u8 { let _a = D(1); let b = D(2); if n == 1 { drop(b); } let v = 200 + n * 60; let _c = D(3); v }
fn main() { let _m = D(0); show!(f(0)); show!(f(1)); }

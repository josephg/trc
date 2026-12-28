use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn g(_: D, _: D, n: u8) -> u8 { n }
fn f(b: bool) -> u8 { let _k = D(9); g(D(1), D(2), if b { return 7 } else { 3 }) }
fn main() { show!(f(true)); show!(f(false)); }

use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn boom(n: u8) -> u8 { if n > 2 { panic!("x") } n }
fn g(_: D, _: u8, _: D) {}
fn main() { let a = D(1); let b = D(2); let c = D(3); g(a, boom(1), b); show!("one"); g(c, boom(3), D(4)); }

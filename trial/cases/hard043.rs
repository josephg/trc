use lab::*; struct S(u8);
impl S { fn me(&self) -> &S { show!("me"); self } fn add(&self, n: u8) -> u8 { self.0 + n } }
fn p(n: u8) -> u8 { show!(n); n }
fn main() { let s = S(4); show!(s.me().add(p(3))); }

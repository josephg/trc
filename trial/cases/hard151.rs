use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
struct P { a: D, b: D, n: u8 }
fn n(x: u8) -> u8 { x - 1 }
fn main() { let p = P { b: D(1), a: D(2), n: n(0) }; show!(p.a.0, p.b.0, p.n); }

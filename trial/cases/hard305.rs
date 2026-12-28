use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
fn mk(n: u8) -> D { if n == 3 { panic!("no") } D(n) }
struct P { a: D, b: (D, D) }
fn main() { let k = D(9); let p = P { b: (mk(1), mk(2)), a: mk(3) }; show!(p.a.0, k.0); }

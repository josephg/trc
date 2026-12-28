use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
struct P { a: D, b: D, c: D }
fn f(n: u8) { let p = P { a: D(1), b: D(2), c: D(3) }; if n == 0 { drop(p.a) } else if n == 1 { drop(p.b); drop(p.c) } else { drop(p) } show!("end"); }
fn main() { f(0); f(1); f(2); }

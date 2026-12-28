use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
struct P { a: D, b: D, n: u8 }
fn main() { let p = P { a: D(1), b: D(2), n: 3 }; let q = P { a: D(4), ..p }; show!(q.b.0, q.n); }

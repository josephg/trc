use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
struct P { a: D, n: u8, b: D }
fn f(o: Option<u8>) -> Option<P> { Some(P { b: D(1), a: D(2), n: o? }) }
fn main() { show!(f(None).is_some()); let p = f(Some(4)).unwrap(); show!(p.n, p.a.0, p.b.0); }

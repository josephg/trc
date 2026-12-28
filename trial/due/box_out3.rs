use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); tick(); } }
struct P { a: D, b: D } fn mk(n: u8) -> D { show!("make", n); tick(); D(n) } fn id<T>(x: T) -> T { tick(); x } fn yes() -> bool { true }
enum O<T> { No, Yes(T) }
impl P { fn me(self) -> P { P { b: self.b, a: self.a } } fn both(a: D, b: D) -> P { P { a, b } } }
fn re(b: Box<P>, y: bool) -> Box<P> { if y { return Box::new((*b).me()); } b } fn main() { let v = re(Box::new(P { a: mk(2), b: mk(3) }), true); show!(v.a.0); let w = re(v, false); show!(w.b.0); }

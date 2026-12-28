use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); tick(); } }
struct P { a: D, b: D } fn mk(n: u8) -> D { show!("make", n); tick(); D(n) } fn id<T>(x: T) -> T { tick(); x } fn yes() -> bool { true }
enum O<T> { No, Yes(T) }
impl P { fn me(self) -> P { P { b: self.b, a: self.a } } fn both(a: D, b: D) -> P { P { a, b } } }
fn bx(b: Box<P>) -> Box<P> { tick(); b } fn main() { let mut v = (mk(1), *bx(Box::new(P { a: mk(2), b: mk(3) }))); show!(v.1.a.0); v = (mk(4), P { a: mk(5), b: mk(6) }); show!(v.0.0); }

use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); tick(); } }
struct P { a: D, b: D } fn mk(n: u8) -> D { show!("make", n); tick(); D(n) } fn id<T>(x: T) -> T { tick(); x } fn yes() -> bool { true }
enum O<T> { No, Yes(T) }
impl P { fn me(self) -> P { P { b: self.b, a: self.a } } fn both(a: D, b: D) -> P { P { a, b } } }
fn put(p: &mut O<P>, x: O<P>) { *p = x; } fn main() { let mut v = O::Yes(P { a: mk(1), b: mk(2) }); put(&mut v, O::Yes(P { a: mk(3), b: mk(4) })); put(&mut v, O::No); let _x: O<D>; }

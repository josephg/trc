use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); tick(); } }
struct P { a: D, b: D } fn mk(n: u8) -> D { show!("make", n); tick(); D(n) } fn id<T>(x: T) -> T { tick(); x } fn yes() -> bool { true }
enum O<T> { No, Yes(T) }
impl P { fn me(self) -> P { P { b: self.b, a: self.a } } fn both(a: D, b: D) -> P { P { a, b } } }
fn o(b: bool) -> Option<D> { let _k = mk(8); if b { Some(mk(1)) } else { None } } fn f(b: bool) -> Option<P> { let _w = mk(2); let a = o(true)?; let b = o(b)?; Some(P { a, b }) } fn main() { f(true); f(false); }

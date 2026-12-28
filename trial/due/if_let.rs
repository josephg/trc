use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); tick(); } }
struct P { a: D, b: D } fn mk(n: u8) -> D { show!("make", n); tick(); D(n) } fn id<T>(x: T) -> T { tick(); x } fn yes() -> bool { true }
enum O<T> { No, Yes(T) }
impl P { fn me(self) -> P { P { b: self.b, a: self.a } } fn both(a: D, b: D) -> P { P { a, b } } }
fn o(n: u8) -> Option<D> { if n > 1 { Some(mk(n)) } else { None } } fn main() { let x = if let Some(d) = o(id(mk(5)).0) { let _q = mk(6); d } else { mk(7) }; show!(x.0); }

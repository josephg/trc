use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); tick(); } }
struct P { a: D, b: D } fn mk(n: u8) -> D { show!("make", n); tick(); D(n) } fn id<T>(x: T) -> T { tick(); x } fn yes() -> bool { true }
enum O<T> { No, Yes(T) }
impl P { fn me(self) -> P { P { b: self.b, a: self.a } } fn both(a: D, b: D) -> P { P { a, b } } }
fn main() { let mut i = 0; let r = loop { let d = mk(i); i += 1; if i == 3 { break d } let _e = mk(i + 10); }; show!(r.0); }

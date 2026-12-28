use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); tick(); } }
struct P { a: D, b: D } fn mk(n: u8) -> D { show!("make", n); tick(); D(n) } fn id<T>(x: T) -> T { tick(); x } fn yes() -> bool { true }
enum O<T> { No, Yes(T) }
impl P { fn me(self) -> P { P { b: self.b, a: self.a } } fn both(a: D, b: D) -> P { P { a, b } } }
fn call(f: impl FnOnce() -> u8) -> u8 { tick(); f() } fn main() { let a = mk(1); let b = mk(2); let n = call(move || { let _t = mk(3); a.0 + b.0 }); show!(n); }

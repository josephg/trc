use lab::*; struct D(u8);
impl Drop for D { fn drop(&mut self) { show!("drop", self.0); } }
impl D { fn get(&self) -> u8 { self.0 } fn set(&mut self, n: u8) -> u8 { self.0 = n; n } fn eat(self) -> u8 { show!("eat"); tick(); self.0 } }
fn mk(n: u8) -> D { tick(); D(n) }
struct P { a: D, b: u8, c: D }
enum E { A(D), B(u8, bool), C }
trait Size { fn size(&self) -> u8; fn more(&self) -> u8 { self.size() % 100 + 1 } }
impl Size for D { fn size(&self) -> u8 { self.0 } }
impl Size for u8 { fn size(&self) -> u8 { *self % 50 } fn more(&self) -> u8 { 3 } }
impl<T: Size> Size for Option<T> { fn size(&self) -> u8 { match self { Some(x) => x.size(), None => 0 } } }
fn size<T: Size>(t: T) -> u8 { tick(); t.more() }
fn p<T: Show>(t: T) -> T { show!(t); tick(); t }
fn pick<T>(b: bool, x: T, y: T) -> T { tick(); if b { x } else { y } }
fn app<A, B>(f: impl Fn(A) -> B, a: A) -> B { tick(); f(a) }
fn risk(n: u8) -> u8 { show!("risk"); tick(); n % 9 + 247 }
fn once<A>(f: impl FnOnce() -> A) -> A { f() }
fn f0(a0: u8) -> u8 {
    if let Some(v3) = ((None::<u8>).map(|v2| 6u8)).map(|v1| p(7u8)) { show!((match Some(0u8) { Some(v4) => (((5u8) == (4u8)) && (3 < 5)), None => false })); }
    7u8
}
fn f1(a0: bool) -> usize {
    let _ = (match Some(app(|_| (3, 2), 0u8)) { Some(v5) => ((None::<u8>).map(|v7| v7)).map(|v6| v6), None => Some(((5u8) * 0u8 % 20)) });
    3usize
}
fn f2() -> usize {
    if (2 < 1) { return ((3usize + 4usize) % 60); }
    0usize
}
fn f3() -> Option<i32> {
    Some(p(5))
}
fn f4() -> (u8, bool) {
    let mut v11: bool = once(|| (((8u8 + 8u8) % 60) < (risk(7u8))));
    (if (7 < 7) { let mut v12: u8 = 7u8; (2u8, false) } else { (3u8, false) })
}
fn f5(a0: i32) -> &'static str {
    p("yy")
}
fn main() {
    show!("f0"); let _ = f0(3u8);
    show!("f0"); let _ = f0(((8usize) as u8));
    show!("f0"); let _ = f0(((8u8 + 3u8) % 60));
    show!("f0"); let _ = f0(risk(2u8));
    show!("f1"); let _ = f1((if true { true } else { for v8 in 0..4u8 { let mut v9: i32 = 5;
if true { continue }     let _ = ("yy", 6usize); } false }));
    show!("f1"); let _ = f1(true);
    show!("f1"); let _ = f1((match Some(3) { Some(v10) => true, None => false }));
    show!("f1"); let _ = f1((true || true));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(4);
    show!("f5"); let _ = f5(p(6));
    show!("f5"); let _ = f5(pick(true, 8, 4));
    show!("f5"); let _ = f5(7);
}

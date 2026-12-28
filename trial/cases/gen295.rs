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
fn f0(a0: usize, a1: (i32, u8)) -> (&'static str, &'static str) {
    ((match None::<u8> { Some(v1) => "x", None => "yy" }), "")
}
fn f1() -> Option<&'static str> {
    ({ if ((6u8) < (4u8)) { return None::<&'static str>; } None::<&'static str> })
}
fn f2(a0: &'static str) -> u8 {
    for v3 in 0..4u8 { if let Some(v5) = (Some(6u8)).map(|v4| v4) { if let Some(v6) = Some(3u8) { let v7: usize = 7usize; } }
    let mut v8: u8 = v3; }
    7u8
}
fn f3() -> &'static str {
    pick((6 < 6), "", "")
}
fn f4(a0: i32, a1: Option<i32>) -> Option<u8> {
    show!(pick(((a0 as usize) < (7usize)), 3usize, 3usize));
    Some(6u8)
}
fn f5() -> bool {
    (((5usize) as i32) == (5 * 8 % 20))
}
fn main() {
    show!("f0"); let _ = f0(((2usize) * 2usize % 20), (match Some(5u8) { Some(v2) => (4, 0u8), None => (7, 3u8) }));
    show!("f0"); let _ = f0((4 as usize), pick(true, (5, 7u8), (4, 3u8)));
    show!("f0"); let _ = f0(app(|_| 6usize, 2u8), (1, 6u8));
    show!("f0"); let _ = f0(("yy").len(), (0, 4u8));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(pick(true, "", "yy"));
    show!("f2"); let _ = f2(app(|_| "x", 2u8));
    show!("f2"); let _ = f2(p("x"));
    show!("f2"); let _ = f2(app(|_| "x", 1u8));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(4, pick(false, None::<i32>, Some(6)));
    show!("f4"); let _ = f4(4, Some(3));
    show!("f4"); let _ = f4(1, (Some(1u8)).map(|v9| 0));
    show!("f4"); let _ = f4((5 * 6 % 20), Some(3));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

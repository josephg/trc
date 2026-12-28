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
fn f0() -> &'static str {
    p("x")
}
fn f1(a0: i32, a1: (bool, bool), a2: usize) -> i32 {
    a0
}
fn f2(a0: (u8, i32), a1: (bool, bool)) -> (&'static str, usize) {
    let _ = (if (({ let _ = ((match Some(true) { Some(v2) => 3u8, None => ((7u8 + 2u8) % 60) }), p(p(5u8))); false }) && false) { show!(6u8); (0usize, "") } else { (8usize, "x") });
    ("yy", 0usize)
}
fn f3() -> Option<&'static str> {
    Some(p("x"))
}
fn f4() -> (bool, bool) {
    let mut v3: (bool, usize) = (!(true || false), (p("x")).len());
    (true, true)
}
fn f5(a0: (i32, usize), a1: Option<bool>) -> usize {
    for v4 in 0..4u8 { if ((("").len()) < (5usize)) { let mut v5: bool = true;
    let mut v6: &'static str = "yy"; } else { show!(0usize); }
    show!("x"); }
    5usize
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((match None::<usize> { Some(v1) => 4, None => 6 }), (true, false), 8usize);
    show!("f1"); let _ = f1(((5u8) as i32), once(|| (false, true)), 1usize);
    show!("f1"); let _ = f1(((5 + 4) % 60), (false, true), 1usize);
    show!("f1"); let _ = f1(((2u8) as i32), once(|| (false, false)), 2usize);
    show!("f2"); let _ = f2(app(|_| (1u8, 8), 6u8), (false, true));
    show!("f2"); let _ = f2((0u8, 2), (false, false));
    show!("f2"); let _ = f2((2u8, 0), (true, true));
    show!("f2"); let _ = f2(({ (7u8, 7) }), ({ show!(7usize); show!(7usize); (true, true) }));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((6, 7usize), Some(false));
    show!("f5"); let _ = f5((1, 5usize), Some(false));
    show!("f5"); let _ = f5((1, 0usize), Some(false));
    show!("f5"); let _ = f5((6, 2usize), Some(false));
}

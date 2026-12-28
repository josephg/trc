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
fn f0(a0: Option<u8>) -> usize {
    ({ (match Some((0, 3u8)) { Some(v1) => 3usize, None => 4usize }) })
}
fn f1(a0: bool, a1: u8) -> (u8, usize) {
    let mut v8: u8 = (if ((if false { if let Some(v4) = Some(Some(5)) { let v5: bool = a0;
    show!(3usize); } let v7 = |v6: u8| { (6, 4) }; let _ = v7(8u8); let _ = v7(5); a1 } else { 1u8 }) < (5u8)) { 7u8 } else { 6u8 });
    (4u8, 7usize)
}
fn f2() -> bool {
    let mut v9: &'static str = pick(((risk(8u8)) == (p(5u8))), p(""), "");
    true
}
fn f3(a0: u8) -> u8 {
    let v11 = |v10: u8| { show!(once(|| 2usize)); p("") }; let _ = v11(7u8); let _ = v11(5);
    show!(((risk(a0) + a0) % 60));
    if ({ let mut v14: bool = app(|_| ({ let mut v12: &'static str = p("x"); ({ if ((if true { show!(once(|| once(|| (1 < 7)))); show!(a0); true } else { false }) && true) { let v13: i32 = 4;
    show!(a0); } true }) }), 3u8); true }) { if let Some(v15) = Some(0u8) { let mut v16: u8 = 3u8;
    let mut v17: u8 = 3u8; }
    show!(2u8); } else { let mut v18: i32 = 7; }
    a0
}
fn f4(a0: (usize, u8)) -> u8 {
    f3(((0u8) * 3u8 % 20))
}
fn f5(a0: (i32, i32), a1: usize) -> &'static str {
    p("x")
}
fn main() {
    show!("f0"); let _ = f0((None::<u8>).map(|v2| v2));
    show!("f0"); let _ = f0(Some(7u8));
    show!("f0"); let _ = f0(Some(3u8));
    show!("f0"); let _ = f0((match None::<u8> { Some(v3) => Some(3u8), None => None::<u8> }));
    show!("f1"); let _ = f1(({ false }), 8u8);
    show!("f1"); let _ = f1(false, risk(8u8));
    show!("f1"); let _ = f1((1 < 5), 7u8);
    show!("f1"); let _ = f1(((2u8) < (2u8)), 2u8);
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(pick(true, 6u8, 5u8));
    show!("f3"); let _ = f3(once(|| 3u8));
    show!("f3"); let _ = f3(((5usize) as u8));
    show!("f3"); let _ = f3((0 as u8));
    show!("f4"); let _ = f4((5usize, 0u8));
    show!("f4"); let _ = f4((7usize, 1u8));
    show!("f4"); let _ = f4((5usize, 6u8));
    show!("f4"); let _ = f4((3usize, 4u8));
    show!("f5"); let _ = f5((4, 0), 6usize);
    show!("f5"); let _ = f5((match None::<u8> { Some(v19) => (6, 1), None => (3, 5) }), 6usize);
    show!("f5"); let _ = f5((3, 5), 3usize);
    show!("f5"); let _ = f5(pick(true, (5, 0), (2, 6)), 2usize);
}

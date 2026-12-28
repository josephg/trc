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
fn f0(a0: u8, a1: u8) -> u8 {
    (a0 * 7u8 % 20)
}
fn f1(a0: i32) -> bool {
    ({ pick(true, false, false) })
}
fn f2(a0: u8, a1: (usize, u8)) -> Option<&'static str> {
    ({ Some("x") })
}
fn f3() -> (bool, u8) {
    (f1(0), 8u8)
}
fn f4(a0: usize) -> bool {
    !(match Some(Some(true)) { Some(v3) => false, None => false })
}
fn f5(a0: (&'static str, i32), a1: bool, a2: u8) -> (&'static str, bool) {
    let v4: (usize, (u8, u8)) = (("x").len(), (3u8, 3u8));
    let v7: usize = app(|_| (match (Some(8u8)).map(|v5| None::<i32>) { Some(v6) => 8usize, None => 6usize }), 6u8);
    ("yy", false)
}
fn main() {
    show!("f0"); let _ = f0(once(|| 5u8), ((4usize) as u8));
    show!("f0"); let _ = f0(risk(4u8), once(|| 6u8));
    show!("f0"); let _ = f0(app(|_| 1u8, 5u8), (if true { let v1: (Option<u8>, Option<bool>) = (Some(6u8), Some(false)); 4u8 } else { 6u8 }));
    show!("f0"); let _ = f0(risk(2u8), 7u8);
    show!("f1"); let _ = f1(0);
    show!("f1"); let _ = f1(p(8));
    show!("f1"); let _ = f1(0);
    show!("f1"); let _ = f1(0);
    show!("f2"); let _ = f2(p(5u8), (1usize, 6u8));
    show!("f2"); let _ = f2((if false { 4u8 } else { let v2: ((u8, usize), u8) = ((7u8, 4usize), 5u8); 3u8 }), (4usize, 2u8));
    show!("f2"); let _ = f2(risk(1u8), (2usize, 0u8));
    show!("f2"); let _ = f2(p(8u8), (1usize, 7u8));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(1usize);
    show!("f4"); let _ = f4(2usize);
    show!("f4"); let _ = f4(((6usize + 7usize) % 60));
    show!("f4"); let _ = f4(({ let _ = Some(5u8); 7usize }));
    show!("f5"); let _ = f5(("", 7), true, 6u8);
    show!("f5"); let _ = f5(pick(false, ("", 8), ("", 2)), true, 8u8);
    show!("f5"); let _ = f5(({ ("yy", 4) }), pick(true, false, false), 4u8);
    show!("f5"); let _ = f5(("", 1), false, 0u8);
}

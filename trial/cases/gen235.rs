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
fn f0(a0: i32) -> u8 {
    let mut v1: i32 = ((((3usize + 4usize) % 60) as i32) * 2 % 20);
    risk(5u8)
}
fn f1() -> usize {
    once(|| p(7usize))
}
fn f2() -> &'static str {
    p("yy")
}
fn f3() -> (u8, i32) {
    let v3: &'static str = p("x");
    (p(3u8), 6)
}
fn f4(a0: bool, a1: u8, a2: u8) -> i32 {
    let mut v4: bool = a0;
    if let Some(v5) = Some(a0) { let v7: u8 = (match Some(pick(true, 8, 5)) { Some(v6) => ((f0(v6)) * 6u8 % 20), None => 1u8 });
    let v8: u8 = 8u8; }
    6
}
fn f5(a0: bool, a1: (u8, i32), a2: i32) -> (&'static str, i32) {
    show!(((if a0 { 7u8 } else { let mut v10: usize = 1usize; 1u8 }) < (1u8)));
    ("x", 7)
}
fn main() {
    show!("f0"); let _ = f0(((5 + 6) % 60));
    show!("f0"); let _ = f0(((6u8) as i32));
    show!("f0"); let _ = f0(({ show!(1u8); let v2: ((&'static str, usize), i32) = (("yy", 8usize), 8); 7 }));
    show!("f0"); let _ = f0(pick(true, 7, 6));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(false, ((8u8 + 5u8) % 60), 1u8);
    show!("f4"); let _ = f4(({ let mut v9: Option<usize> = None::<usize>; false }), 1u8, 2u8);
    show!("f4"); let _ = f4((true && false), 2u8, 6u8);
    show!("f4"); let _ = f4(((0usize) == (2usize)), 8u8, 2u8);
    show!("f5"); let _ = f5((false && true), (3u8, 8), 0);
    show!("f5"); let _ = f5(once(|| true), (match None::<u8> { Some(v11) => (5u8, 5), None => (0u8, 5) }), 4);
    show!("f5"); let _ = f5(((3usize) < (4usize)), (1u8, 5), 5);
    show!("f5"); let _ = f5((false && true), (6u8, 5), 7);
}

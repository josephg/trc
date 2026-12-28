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
fn f0() -> (u8, usize) {
    (risk(0u8), 2usize)
}
fn f1() -> usize {
    let mut v6: bool = ((if ({ false }) { if let Some(v1) = None::<u8> { let _ = Some(""); } let mut v2: bool = false; v2 } else { let v4 = |v3: u8| { let mut v5: i32 = 2; let _ = (4u8, 3u8); (8usize, 2) }; let _ = v4(7u8); let _ = v4(5); true }) && true);
    3usize
}
fn f2() -> (bool, &'static str) {
    once(|| (true, "yy"))
}
fn f3() -> u8 {
    pick((false && true), 5u8, 6u8)
}
fn f4(a0: i32, a1: (i32, u8), a2: i32) -> &'static str {
    show!(((pick((true && true), app(|_| 2usize, 3u8), p(1usize)) + ({ f1() })) % 60));
    p("yy")
}
fn f5(a0: (&'static str, u8), a1: u8, a2: (u8, &'static str)) -> (u8, u8) {
    if ((match Some((5u8, "")) { Some(v9) => 8, None => 4 }) == 4) { let mut v10: (u8, (i32, &'static str)) = (4u8, (7, ""));
    v10 = (2u8, (0, "x")); } else {  }
    (8u8, 7u8)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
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
    show!("f4"); let _ = f4(((7 + 0) % 60), (0, 8u8), 8);
    show!("f4"); let _ = f4(({ let mut v7: Option<(u8, i32)> = Some((7u8, 3)); let v8: usize = 8usize; 2 }), (3, 3u8), 8);
    show!("f4"); let _ = f4(pick(true, 3, 1), (2, 0u8), 7);
    show!("f4"); let _ = f4(((8 + 0) % 60), (8, 7u8), 2);
    show!("f5"); let _ = f5(({ show!(3u8); let _ = None::<i32>; ("yy", 2u8) }), 1u8, (3u8, ""));
    show!("f5"); let _ = f5(("yy", 5u8), 8u8, (6u8, ""));
    show!("f5"); let _ = f5(pick(true, ("", 5u8), ("x", 1u8)), 0u8, (8u8, "x"));
    show!("f5"); let _ = f5(("yy", 5u8), 3u8, (2u8, "x"));
}

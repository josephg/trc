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
fn f0() -> (bool, bool) {
    (match Some((6usize, 2usize)) { Some(v1) => (true, false), None => (true, true) })
}
fn f1(a0: u8, a1: u8) -> (u8, u8) {
    (pick(true, a1, a1), a1)
}
fn f2(a0: i32, a1: usize) -> &'static str {
    if let Some(v4) = app(|_| Some((8, 8)), 7u8) { if let Some(v5) = None::<usize> { let _ = Some(6usize); }
    if true { show!(5u8);
    show!("yy"); } else { if let Some(v6) = None::<u8> { let v7: u8 = 5u8;
    let mut v8: u8 = v6; } } }
    "x"
}
fn f3(a0: &'static str) -> (i32, u8) {
    ((6 * 8 % 20), 7u8)
}
fn f4(a0: u8, a1: i32, a2: i32) -> (bool, u8) {
    let mut v9: u8 = a0;
    let mut v11: (i32, u8) = pick((v9 < (risk(a0))), ((match Some(1usize) { Some(v10) => a1, None => 4 }), a0), (2, 6u8));
    (true, 4u8)
}
fn f5(a0: &'static str) -> i32 {
    p(pick(false, 4, 4))
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(risk(7u8), (match Some(2) { Some(v2) => 5u8, None => 1u8 }));
    show!("f1"); let _ = f1(({ 0u8 }), 7u8);
    show!("f1"); let _ = f1(p(0u8), ({ 1u8 }));
    show!("f1"); let _ = f1((match Some(6u8) { Some(v3) => 0u8, None => 6u8 }), 3u8);
    show!("f2"); let _ = f2(((7 + 7) % 60), 8usize);
    show!("f2"); let _ = f2(pick(true, 5, 0), 0usize);
    show!("f2"); let _ = f2(pick(true, 6, 2), 8usize);
    show!("f2"); let _ = f2((if true { 7 } else { 2 }), 2usize);
    show!("f3"); let _ = f3((if true { "yy" } else { show!(8u8); "x" }));
    show!("f3"); let _ = f3(p(""));
    show!("f3"); let _ = f3(p(""));
    show!("f3"); let _ = f3(p("x"));
    show!("f4"); let _ = f4((match None::<usize> { Some(v12) => 3u8, None => 0u8 }), 6, 1);
    show!("f4"); let _ = f4(pick(false, 3u8, 5u8), 6, 2);
    show!("f4"); let _ = f4((if true { let v14 = |v13: u8| { false }; let _ = v14(0u8); let _ = v14(4); 2u8 } else { show!(2u8); 3u8 }), 8, 2);
    show!("f4"); let _ = f4(((3u8) * 3u8 % 20), pick(true, 4, 6), 7);
    show!("f5"); let _ = f5(pick(true, "", ""));
    show!("f5"); let _ = f5(p(""));
    show!("f5"); let _ = f5(p(""));
    show!("f5"); let _ = f5(f2(1, 5usize));
}

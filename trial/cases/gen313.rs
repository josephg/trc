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
fn f0(a0: &'static str, a1: (u8, &'static str)) -> E {
    ({ if pick(false, true, false) { return E::A(D(6)); } E::B(1, false) })
}
fn f1() -> Option<i32> {
    ((None::<u8>).map(|v3| None::<i32>))?
}
fn f2(a0: D) -> D {
    a0
}
fn f3() -> Vec<u8> {
    ({ let mut v7: Vec<u8> = Vec::new(); v7.push(p(8u8)); v7 })
}
fn f4(a0: D, a1: Option<u8>, a2: D) -> Option<D> {
    Some(a0)
}
fn f5(a0: D) -> Option<i32> {
    let v10: Option<P> = Some(({ if true { return Some(6); } P { a: D(4), b: 4, c: D(14) } }));
    Some(8)
}
fn main() {
    show!("f0"); let _ = f0(({ if false { for v1 in 0..3u8 { show!("yy");
    let mut v2: P = P { a: D(3), b: 3, c: D(13) }; }
    show!(7u8); } else { let _ = Vec::<i32>::new(); } "x" }), (5u8, "x"));
    show!("f0"); let _ = f0("", (8u8, "x"));
    show!("f0"); let _ = f0("yy", (1u8, "x"));
    show!("f0"); let _ = f0(p("yy"), (3u8, "yy"));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(mk(6u8));
    show!("f2"); let _ = f2((match E::C { E::A(v4) => D(4), E::B(v5, v6) if v6 => D(4), _ => D(2) }));
    show!("f2"); let _ = f2(pick(true, D(7), D(5)));
    show!("f2"); let _ = f2(D(7u8));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((P { a: D(8), b: 8, c: D(18) }).c, Some(0u8), D(0));
    show!("f4"); let _ = f4(mk(5u8), ({ let v8: E = E::C; let mut v9: Vec<u8> = Vec::<u8>::new(); Some(8u8) }), D(0));
    show!("f4"); let _ = f4((P { a: D(6), b: 6, c: D(16) }).a, Some(6u8), D(0));
    show!("f4"); let _ = f4(pick(false, D(5), D(5)), Some(6u8), D(4));
    show!("f5"); let _ = f5(pick(false, D(3), D(0)));
    show!("f5"); let _ = f5((if false { if false { let mut v11: usize = 5usize;
    let v12: D = D(0); } else { let mut v13: Option<Vec<usize>> = None::<Vec<usize>>; } let mut v14: bool = true; D(7) } else { D(1) }));
    show!("f5"); let _ = f5((P { a: D(8), b: 8, c: D(18) }).c);
    show!("f5"); let _ = f5(D(8u8));
}

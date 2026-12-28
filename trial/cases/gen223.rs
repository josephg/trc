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
fn f0() -> u8 {
    4u8
}
fn f1() -> u8 {
    let mut v1: u8 = risk(p(((3u8) * 3u8 % 20)));
    v1 = v1;
    ((v1 + 7u8) % 60)
}
fn f2(a0: u8, a1: bool) -> usize {
    let _ = Some(p(pick(false, 4u8, 2u8)));
    let v2: &'static str = p("");
    show!(a0);
    let mut v3: (Option<i32>, u8) = (Some(((5u8) as i32)), a0);
    3usize
}
fn f3() -> usize {
    let mut v7: i32 = (match once(|| Some("yy")) { Some(v5) => ((((8u8) as i32) + (match Some(4) { Some(v6) => v6, None => 2 })) % 60), None => 5 });
    ((once(|| 3usize)) * 6usize % 20)
}
fn f4(a0: i32) -> u8 {
    show!(0u8);
    let v8: u8 = ((5u8 + risk(((6u8 + 5u8) % 60))) % 60);
    let v12: (u8, (u8, bool)) = (v8, (v8, ({ let mut v10: Option<u8> = (None::<u8>).map(|v9| 6u8); let v11: u8 = 7u8; true })));
    4u8
}
fn f5(a0: u8, a1: (usize, u8), a2: &'static str) -> bool {
    !(app(|_| false, 8u8))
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
    show!("f2"); let _ = f2(risk(4u8), (false || true));
    show!("f2"); let _ = f2(((0u8) * 2u8 % 20), (match Some(3u8) { Some(v4) => true, None => true }));
    show!("f2"); let _ = f2(((6u8 + 7u8) % 60), true);
    show!("f2"); let _ = f2(f1(), ((3usize) < (8usize)));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(((7usize) as i32));
    show!("f4"); let _ = f4(once(|| 5));
    show!("f4"); let _ = f4((match Some(true) { Some(v13) => 5, None => 3 }));
    show!("f4"); let _ = f4(({ 8 }));
    show!("f5"); let _ = f5(({ 0u8 }), (2usize, 3u8), "");
    show!("f5"); let _ = f5(({ 1u8 }), (1usize, 4u8), "x");
    show!("f5"); let _ = f5(f0(), app(|_| (2usize, 0u8), 4u8), "yy");
    show!("f5"); let _ = f5(((8u8 + 6u8) % 60), (6usize, 0u8), "");
}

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
fn f0(a0: i32) -> i32 {
    if let Some(v1) = Some(((7u8) < (2u8))) { if let Some(v2) = Some(((5usize + 7usize) % 60)) { show!(""); }
    let mut v3: i32 = a0; }
    2
}
fn f1(a0: &'static str) -> (usize, i32) {
    let v9: bool = (match (match pick(true, None::<i32>, Some(1)) { Some(v6) => (Some(1u8)).map(|v7| ("", false)), None => Some(("x", false)) }) { Some(v8) => ((7usize) == (1usize)), None => (((8usize) * 0usize % 20) < (5usize)) });
    (3usize, 2)
}
fn f2(a0: Option<i32>) -> i32 {
    let mut v14: &'static str = p("");
    let mut v16: u8 = (((((1u8 + 4u8) % 60) + (match Some(7u8) { Some(v15) => 4u8, None => 5u8 })) % 60) * 5u8 % 20);
    0
}
fn f3(a0: u8, a1: bool, a2: u8) -> (u8, &'static str) {
    (2u8, p("yy"))
}
fn f4(a0: bool, a1: Option<i32>, a2: usize) -> (&'static str, usize) {
    (({ if a0 { show!(a2); } "" }), a2)
}
fn f5(a0: bool) -> (&'static str, u8) {
    (p("x"), pick(false, 6u8, 8u8))
}
fn main() {
    show!("f0"); let _ = f0((match Some((8usize, 6u8)) { Some(v4) => 3, None => 8 }));
    show!("f0"); let _ = f0(({ 2 }));
    show!("f0"); let _ = f0((if true { 2 } else { let mut v5: u8 = 1u8; 8 }));
    show!("f0"); let _ = f0((6 * 4 % 20));
    show!("f1"); let _ = f1((match Some(Some(8u8)) { Some(v10) => "yy", None => "" }));
    show!("f1"); let _ = f1(p(""));
    show!("f1"); let _ = f1((if false { "yy" } else { let v12 = |v11: u8| { show!(v11); if true { if false { let mut v13: &'static str = ""; } else { show!(false); } } Some(8u8) }; let _ = v12(2u8); let _ = v12(7); if true { show!(5); } else { show!(1u8); } "yy" }));
    show!("f1"); let _ = f1(p("x"));
    show!("f2"); let _ = f2(once(|| Some(4)));
    show!("f2"); let _ = f2((Some(8u8)).map(|v17| 5));
    show!("f2"); let _ = f2((None::<u8>).map(|v18| 0));
    show!("f2"); let _ = f2(({ None::<i32> }));
    show!("f3"); let _ = f3(((6usize) as u8), (match None::<(u8, i32)> { Some(v19) => false, None => true }), 1u8);
    show!("f3"); let _ = f3(risk(8u8), (true && true), 8u8);
    show!("f3"); let _ = f3(3u8, (false || true), 8u8);
    show!("f3"); let _ = f3(app(|_| 3u8, 2u8), (match Some(5u8) { Some(v20) => false, None => true }), 2u8);
    show!("f4"); let _ = f4(true, Some(3), 4usize);
    show!("f4"); let _ = f4(({ show!(4u8); false }), Some(7), 3usize);
    show!("f4"); let _ = f4((true || true), None::<i32>, 6usize);
    show!("f4"); let _ = f4((true && true), Some(8), 0usize);
    show!("f5"); let _ = f5(!true);
    show!("f5"); let _ = f5(({ show!(1u8); show!("x"); true }));
    show!("f5"); let _ = f5((true && true));
    show!("f5"); let _ = f5((true || false));
}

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
fn f0(a0: u8, a1: (&'static str, usize), a2: &'static str) -> (i32, usize) {
    show!(a2);
    (((1u8) as i32), 6usize)
}
fn f1(a0: bool) -> i32 {
    ((((3 + 4) % 60) + 8) % 60)
}
fn f2(a0: (usize, usize)) -> (u8, u8) {
    if (match Some(None::<u8>) { Some(v2) => true, None => true }) { return app(|_| (7u8, 2u8), 5u8); }
    if let Some(v3) = Some(p(6usize)) { if pick(true, true, false) { return (1u8, 4u8); }
    let mut v4: u8 = 4u8; }
    (6u8, 0u8)
}
fn f3() -> i32 {
    if ((1u8) == (2u8)) { return (if false { 6 } else { 2 }); }
    2
}
fn f4(a0: i32, a1: (u8, u8)) -> (u8, u8) {
    for v6 in 0..2u8 { let v8 = |v7: u8| { ((v6 + 3u8) % 60) }; let _ = v8(7u8); let _ = v8(7);
    show!((((!false) || ((3u8) == (2u8))) || true)); }
    (2u8, 4u8)
}
fn f5(a0: i32, a1: Option<u8>) -> (usize, &'static str) {
    (((7usize) * 3usize % 20), "yy")
}
fn main() {
    show!("f0"); let _ = f0((if true { show!(1usize); show!(2u8); 2u8 } else { show!(4); show!(true); 5u8 }), ("x", 5usize), "x");
    show!("f0"); let _ = f0(once(|| 7u8), ("yy", 5usize), "");
    show!("f0"); let _ = f0(((7u8) * 3u8 % 20), pick(false, ("yy", 8usize), ("x", 4usize)), "yy");
    show!("f0"); let _ = f0((0 as u8), (match Some(3u8) { Some(v1) => ("", 8usize), None => ("", 6usize) }), "x");
    show!("f1"); let _ = f1(((6usize) < (6usize)));
    show!("f1"); let _ = f1(false);
    show!("f1"); let _ = f1(((8usize) < (4usize)));
    show!("f1"); let _ = f1(((0usize) == (0usize)));
    show!("f2"); let _ = f2(({ show!("yy"); (1usize, 0usize) }));
    show!("f2"); let _ = f2((4usize, 5usize));
    show!("f2"); let _ = f2((1usize, 6usize));
    show!("f2"); let _ = f2((match Some(Some(false)) { Some(v5) => (6usize, 7usize), None => (2usize, 7usize) }));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(once(|| 5), (match Some(("", 0u8)) { Some(v9) => (5u8, 4u8), None => (7u8, 4u8) }));
    show!("f4"); let _ = f4(((3 + 7) % 60), (7u8, 2u8));
    show!("f4"); let _ = f4(f3(), (match None::<u8> { Some(v10) => (2u8, 0u8), None => (0u8, 4u8) }));
    show!("f4"); let _ = f4(((2usize) as i32), once(|| (3u8, 2u8)));
    show!("f5"); let _ = f5(p(6), Some(7u8));
    show!("f5"); let _ = f5(f1(true), app(|_| Some(8u8), 1u8));
    show!("f5"); let _ = f5(({ for v11 in 0..3u8 { for v12 in 0..4u8 { let mut v13: ((usize, u8), bool) = ((6usize, 5u8), true);
if true { break } }
    for v14 in 0..3u8 { let mut v15: u8 = 7u8;
    let mut v16: usize = 3usize; } } show!("yy"); 5 }), Some(8u8));
    show!("f5"); let _ = f5(((1u8) as i32), pick(true, Some(2u8), Some(6u8)));
}

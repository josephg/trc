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
fn f0(a0: (i32, bool)) -> usize {
    let mut v1: usize = 1usize;
    ((v1 + v1) % 60)
}
fn f1(a0: usize, a1: bool) -> (bool, usize) {
    let mut v8: u8 = p(app(|_| pick(a1, 8u8, 7u8), 5u8));
    (true, 8usize)
}
fn f2(a0: (&'static str, bool), a1: usize, a2: (usize, i32)) -> usize {
    show!(((if (8 < 6) { true } else { false }) || true));
    a1
}
fn f3(a0: usize, a1: Option<u8>, a2: &'static str) -> u8 {
    for v13 in 0..2u8 { let mut v14: usize = a0;
if once(|| false) { break }     let v15: i32 = ({ 0 }); }
    0u8
}
fn f4(a0: i32, a1: u8, a2: u8) -> &'static str {
    once(|| p(""))
}
fn f5(a0: u8, a1: usize) -> usize {
    let v18: u8 = 2u8;
    (p("x")).len()
}
fn main() {
    show!("f0"); let _ = f0((6, false));
    show!("f0"); let _ = f0((8, false));
    show!("f0"); let _ = f0((1, true));
    show!("f0"); let _ = f0((if true { let mut v2: i32 = 1; (6, false) } else { let v3: usize = 0usize; for v4 in 0..4u8 { for v5 in 0..3u8 { if true { let v6: Option<i32> = Some(3);
    let mut v7: (u8, i32) = (1u8, 4); }
    show!(4); }
    show!(false); } (0, true) }));
    show!("f1"); let _ = f1(p(3usize), (if false { false } else { if false { show!(4u8);
    let mut v9: (u8, usize) = (7u8, 6usize); } else { show!("x"); } false }));
    show!("f1"); let _ = f1(((5usize + 0usize) % 60), true);
    show!("f1"); let _ = f1(((2usize) * 2usize % 20), !true);
    show!("f1"); let _ = f1(8usize, (match Some(3) { Some(v10) => true, None => true }));
    show!("f2"); let _ = f2((if false { ("", false) } else { for v11 in 0..4u8 { let mut v12: u8 = 1u8; } let _ = None::<u8>; ("", true) }), 3usize, (4usize, 4));
    show!("f2"); let _ = f2(("yy", true), 0usize, (6usize, 1));
    show!("f2"); let _ = f2((if true { ("", false) } else { let _ = Some(4u8); ("", true) }), 7usize, (4usize, 4));
    show!("f2"); let _ = f2(("x", true), 3usize, (2usize, 4));
    show!("f3"); let _ = f3((match Some(2usize) { Some(v16) => v16, None => 6usize }), None::<u8>, "x");
    show!("f3"); let _ = f3(8usize, Some(2u8), "");
    show!("f3"); let _ = f3(once(|| 6usize), ({ let _ = ("", true); let v17: Option<(u8, bool)> = Some((7u8, true)); None::<u8> }), "x");
    show!("f3"); let _ = f3(((5u8) as usize), app(|_| Some(6u8), 4u8), "yy");
    show!("f4"); let _ = f4(once(|| 2), (0 as u8), 2u8);
    show!("f4"); let _ = f4((7 * 7 % 20), p(0u8), 8u8);
    show!("f4"); let _ = f4(once(|| 3), risk(7u8), 0u8);
    show!("f4"); let _ = f4((8 * 6 % 20), risk(8u8), 2u8);
    show!("f5"); let _ = f5((5 as u8), (match None::<u8> { Some(v19) => 4usize, None => 3usize }));
    show!("f5"); let _ = f5(f3(0usize, Some(5u8), ""), 6usize);
    show!("f5"); let _ = f5(pick(false, 3u8, 3u8), 0usize);
    show!("f5"); let _ = f5(6u8, (if true { show!("x"); show!(7u8); 2usize } else { let mut v20: Option<i32> = Some(1); show!(false); 2usize }));
}

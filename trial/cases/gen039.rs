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
fn f0() -> i32 {
    for v1 in 0..3u8 { let mut v2: &'static str = p("yy");
if (if false { false } else { show!((v1 < (7u8))); let v3: i32 = ((once(|| ((8u8) as i32)) + (((1u8) as usize) as i32)) % 60); true }) { break }     for v4 in 0..2u8 { let _ = Some(7u8);
if false { break }     for v5 in 0..4u8 { let v6: bool = false;
if v6 { break }     let _ = (3usize, 1); } } }
    8
}
fn f1(a0: u8, a1: i32, a2: usize) -> u8 {
    let v8 = |v7: u8| { (a2, (a0 < (7u8))) }; let _ = v8(7u8); let _ = v8(8);
    a0
}
fn f2(a0: usize, a1: &'static str) -> &'static str {
    p("")
}
fn f3(a0: (&'static str, bool), a1: Option<u8>) -> Option<u8> {
    let v13: (u8, u8) = (match ({ let v11 = |v10: u8| { ((({ if false { let _ = a1;
    show!(6u8); } 2 }) + 3) % 60) }; let _ = v11(2u8); let _ = v11(2); Some(6usize) }) { Some(v12) => (3u8, 0u8), None => (1u8, 8u8) });
    Some(4u8)
}
fn f4() -> u8 {
    if app(|_| true, 0u8) { return ({ 5u8 }); }
    let v14: (u8, Option<u8>) = (8u8, Some(risk(6u8)));
    let mut v15: i32 = 5;
    let v16: i32 = v15;
    pick(((7usize) == (4usize)), 1u8, 4u8)
}
fn f5(a0: u8) -> usize {
    p(pick(true, 5usize, 2usize))
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(2u8, 1, 2usize);
    show!("f1"); let _ = f1((match None::<(&'static str, i32)> { Some(v9) => 8u8, None => 3u8 }), 1, 1usize);
    show!("f1"); let _ = f1(pick(false, 5u8, 4u8), 0, 8usize);
    show!("f1"); let _ = f1(((4usize) as u8), ((5usize) as i32), 5usize);
    show!("f2"); let _ = f2(5usize, p("x"));
    show!("f2"); let _ = f2(once(|| 1usize), p(""));
    show!("f2"); let _ = f2(((0usize + 1usize) % 60), "x");
    show!("f2"); let _ = f2(p(8usize), p(""));
    show!("f3"); let _ = f3(("", true), Some(7u8));
    show!("f3"); let _ = f3(("x", false), Some(3u8));
    show!("f3"); let _ = f3(app(|_| ("yy", true), 4u8), Some(6u8));
    show!("f3"); let _ = f3(pick(false, ("yy", false), ("", true)), Some(8u8));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(p(5u8));
    show!("f5"); let _ = f5(p(6u8));
    show!("f5"); let _ = f5(risk(2u8));
    show!("f5"); let _ = f5(f1(1u8, 6, 3usize));
}

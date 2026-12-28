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
fn f0(a0: i32, a1: Option<i32>, a2: &'static str) -> bool {
    let mut v1: bool = !(((5usize) * 5usize % 20) < (3usize));
    false
}
fn f1(a0: &'static str, a1: i32) -> Option<u8> {
    Some(((8u8 + 1u8) % 60))
}
fn f2(a0: usize) -> usize {
    let v2: u8 = ((((8usize) as u8) + 1u8) % 60);
    0usize
}
fn f3() -> bool {
    let v3: u8 = once(|| p(p(7u8)));
    (match None::<(bool, usize)> { Some(v4) => true, None => true })
}
fn f4(a0: u8) -> (u8, bool) {
    (a0, (a0 < (1u8)))
}
fn f5(a0: i32, a1: (u8, &'static str), a2: u8) -> Option<bool> {
    show!(7);
    let _ = app(|_| pick(true, ("", false), ("", false)), 2u8);
    for v5 in 0..4u8 { let v7 = |v6: u8| { show!(!(true && true)); 4usize }; let _ = v7(7u8); let _ = v7(2);
    let mut v8: bool = false; }
    Some(false)
}
fn main() {
    show!("f0"); let _ = f0(((0 + 4) % 60), Some(8), "");
    show!("f0"); let _ = f0(4, Some(4), "");
    show!("f0"); let _ = f0(((6 + 3) % 60), None::<i32>, "");
    show!("f0"); let _ = f0((if true { show!(""); 6 } else { show!(true); 4 }), Some(1), "x");
    show!("f1"); let _ = f1(p(""), pick(true, 8, 2));
    show!("f1"); let _ = f1(p(""), ((7 + 0) % 60));
    show!("f1"); let _ = f1("", (4 * 3 % 20));
    show!("f1"); let _ = f1(p("x"), ((6 + 2) % 60));
    show!("f2"); let _ = f2((3 as usize));
    show!("f2"); let _ = f2(pick(false, 3usize, 0usize));
    show!("f2"); let _ = f2(("x").len());
    show!("f2"); let _ = f2(((5usize + 6usize) % 60));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(((2u8 + 2u8) % 60));
    show!("f4"); let _ = f4(2u8);
    show!("f4"); let _ = f4(risk(6u8));
    show!("f4"); let _ = f4(((8u8 + 4u8) % 60));
    show!("f5"); let _ = f5(app(|_| 5, 2u8), (match Some(8) { Some(v9) => (4u8, ""), None => (3u8, "yy") }), 0u8);
    show!("f5"); let _ = f5((if false { let mut v10: u8 = 2u8; if true { let mut v11: &'static str = "";
    show!(v10); } 4 } else { let v12: u8 = 8u8; 2 }), (7u8, "x"), 7u8);
    show!("f5"); let _ = f5(((6usize) as i32), (8u8, "x"), 6u8);
    show!("f5"); let _ = f5(2, (if true { (0u8, "yy") } else { (5u8, "") }), 2u8);
}

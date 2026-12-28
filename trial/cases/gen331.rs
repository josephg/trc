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
fn f0(a0: &'static str, a1: &'static str, a2: (usize, i32)) -> usize {
    ((((3usize + 8usize) % 60) + 5usize) % 60)
}
fn f1() -> bool {
    ((pick(true, 6usize, 5usize)) == (2usize))
}
fn f2(a0: u8, a1: usize, a2: &'static str) -> u8 {
    if f1() { return a0; }
    let _ = ((a0 as i32), p("yy"));
    a0
}
fn f3(a0: u8) -> &'static str {
    p("x")
}
fn f4(a0: &'static str, a1: u8, a2: usize) -> &'static str {
    show!(a1);
    let mut v6: i32 = (((((a1 as i32) + (a2 as i32)) % 60) + pick((1 < 6), (a2 as i32), 5)) % 60);
    a0
}
fn f5() -> i32 {
    (match (Some(4u8)).map(|v7| "yy") { Some(v8) => 2, None => 2 })
}
fn main() {
    show!("f0"); let _ = f0(p(""), (match Some(true) { Some(v1) => "yy", None => "" }), (7usize, 6));
    show!("f0"); let _ = f0((match None::<&'static str> { Some(v2) => "yy", None => "" }), "x", (8usize, 2));
    show!("f0"); let _ = f0(({ show!(5usize); let mut v3: u8 = 1u8; "" }), "yy", (4usize, 7));
    show!("f0"); let _ = f0(p(""), (match Some(6u8) { Some(v4) => "x", None => "" }), (6usize, 0));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(((7u8 + 6u8) % 60), 4usize, "x");
    show!("f2"); let _ = f2(7u8, ((4u8) as usize), "x");
    show!("f2"); let _ = f2(8u8, (6 as usize), "x");
    show!("f2"); let _ = f2(({ let mut v5: i32 = 1; show!(v5); 3u8 }), 5usize, "");
    show!("f3"); let _ = f3(pick(false, 7u8, 0u8));
    show!("f3"); let _ = f3(((4u8) * 4u8 % 20));
    show!("f3"); let _ = f3(((5usize) as u8));
    show!("f3"); let _ = f3((1 as u8));
    show!("f4"); let _ = f4(p("x"), pick(false, 5u8, 5u8), 2usize);
    show!("f4"); let _ = f4(p(""), (2 as u8), 7usize);
    show!("f4"); let _ = f4(p("yy"), f2(1u8, 8usize, "yy"), 0usize);
    show!("f4"); let _ = f4(p("x"), ((2u8 + 7u8) % 60), 7usize);
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

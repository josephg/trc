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
fn f0(a0: (u8, &'static str)) -> (bool, i32) {
    ({ once(|| (true, 1)) })
}
fn f1(a0: (&'static str, &'static str)) -> usize {
    let v4: i32 = (((((1u8) as i32) + 6) % 60) * 2 % 20);
    5usize
}
fn f2() -> (i32, bool) {
    pick(false, (1, true), (8, true))
}
fn f3(a0: (usize, u8), a1: u8) -> (&'static str, u8) {
    (pick(true, "yy", "x"), 3u8)
}
fn f4(a0: &'static str) -> &'static str {
    let mut v10: (i32, usize) = ({ (if (if false { false } else { false }) { show!(p(({ let mut v5: usize = ((((7usize) * 5usize % 20) as i32) as usize); ((7u8 + 0u8) % 60) }))); (7, 5usize) } else { let mut v6: bool = false; let v8 = |v7: u8| { show!(2u8); let mut v9: usize = 5usize; true }; let _ = v8(8u8); let _ = v8(2); (0, 5usize) }) });
    "x"
}
fn f5(a0: (u8, u8), a1: i32) -> i32 {
    if ((0usize) < (5usize)) { return a1; }
    ((risk(5u8)) as i32)
}
fn main() {
    show!("f0"); let _ = f0((4u8, "x"));
    show!("f0"); let _ = f0((if false { (0u8, "") } else { show!(8u8); if false { let mut v1: i32 = 6;
    let mut v2: usize = 0usize; } else { let v3: (u8, Option<&'static str>) = (0u8, Some("x")); } (6u8, "yy") }));
    show!("f0"); let _ = f0((8u8, ""));
    show!("f0"); let _ = f0((3u8, "x"));
    show!("f1"); let _ = f1(("", ""));
    show!("f1"); let _ = f1(("yy", "x"));
    show!("f1"); let _ = f1(once(|| ("yy", "x")));
    show!("f1"); let _ = f1(("", ""));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(app(|_| (8usize, 7u8), 0u8), ((2u8 + 8u8) % 60));
    show!("f3"); let _ = f3(({ (3usize, 2u8) }), pick(false, 8u8, 6u8));
    show!("f3"); let _ = f3(once(|| (7usize, 1u8)), p(5u8));
    show!("f3"); let _ = f3((2usize, 3u8), risk(2u8));
    show!("f4"); let _ = f4(p("yy"));
    show!("f4"); let _ = f4(app(|_| "", 6u8));
    show!("f4"); let _ = f4(p("yy"));
    show!("f4"); let _ = f4((if false { let v12 = |v11: u8| { show!(v11); 1usize }; let _ = v12(5u8); let _ = v12(5); let v13: u8 = 7u8; "x" } else { let _ = Some(7u8); "yy" }));
    show!("f5"); let _ = f5(pick(true, (4u8, 5u8), (5u8, 7u8)), 2);
    show!("f5"); let _ = f5(pick(false, (2u8, 2u8), (2u8, 2u8)), 7);
    show!("f5"); let _ = f5((0u8, 2u8), 3);
    show!("f5"); let _ = f5((7u8, 7u8), 7);
}

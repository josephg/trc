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
fn f0(a0: Option<i32>, a1: &'static str, a2: u8) -> usize {
    (match (match None::<&'static str> { Some(v1) => Some(Some(5)), None => Some(Some(2)) }) { Some(v2) => 2usize, None => 2usize })
}
fn f1(a0: &'static str) -> i32 {
    (if ({ let mut v4: Option<u8> = Some(6u8); false }) { 0 } else { 0 })
}
fn f2() -> i32 {
    let v5: &'static str = p("x");
    let v6: (Option<bool>, bool) = once(|| (Some(false), true));
    ((pick(true, 6, 7) + 0) % 60)
}
fn f3(a0: bool, a1: u8, a2: i32) -> &'static str {
    let v7: u8 = ({ 5u8 });
    p("yy")
}
fn f4(a0: usize, a1: (u8, bool), a2: (usize, bool)) -> usize {
    if let Some(v14) = (if (a0 == a0) { let v9: u8 = risk((a0 as u8)); let v12: bool = pick((match Some((true, "yy")) { Some(v10) => (match Some(5u8) { Some(v11) => true, None => true }), None => false }), false, false); None::<Option<i32>> } else { let mut v13: &'static str = "yy"; show!(1u8); Some(Some(0)) }) { show!(false);
    let mut v15: &'static str = ""; }
    6usize
}
fn f5(a0: i32, a1: &'static str, a2: bool) -> (u8, bool) {
    if pick(true, false, false) { return (1u8, a2); }
    show!(p((p("x")).len()));
    if a2 { return (6u8, true); }
    once(|| (2u8, false))
}
fn main() {
    show!("f0"); let _ = f0(Some(4), p("yy"), 1u8);
    show!("f0"); let _ = f0(Some(6), p("x"), 7u8);
    show!("f0"); let _ = f0((match Some(5u8) { Some(v3) => Some(3), None => Some(4) }), "", 4u8);
    show!("f0"); let _ = f0(({ let _ = None::<usize>; None::<i32> }), "x", 8u8);
    show!("f1"); let _ = f1(pick(true, "yy", "yy"));
    show!("f1"); let _ = f1("");
    show!("f1"); let _ = f1(p("yy"));
    show!("f1"); let _ = f1("");
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(((0u8) < (6u8)), 4u8, 6);
    show!("f3"); let _ = f3(pick(true, true, true), 4u8, 2);
    show!("f3"); let _ = f3(false, ((1u8 + 1u8) % 60), 6);
    show!("f3"); let _ = f3((match Some(6) { Some(v8) => true, None => true }), 1u8, 4);
    show!("f4"); let _ = f4(((0usize) * 7usize % 20), once(|| (7u8, false)), (6usize, true));
    show!("f4"); let _ = f4(((3usize + 5usize) % 60), (1u8, true), (7usize, true));
    show!("f4"); let _ = f4((match Some("x") { Some(v16) => 2usize, None => 0usize }), (7u8, true), (0usize, false));
    show!("f4"); let _ = f4((8 as usize), (2u8, false), (2usize, true));
    show!("f5"); let _ = f5(((3u8) as i32), p("yy"), true);
    show!("f5"); let _ = f5(((7 + 7) % 60), "", false);
    show!("f5"); let _ = f5(7, app(|_| "", 2u8), false);
    show!("f5"); let _ = f5(p(5), app(|_| "x", 3u8), false);
}

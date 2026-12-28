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
fn f0() -> bool {
    for v1 in 0..2u8 { let mut v2: &'static str = "yy"; }
    true
}
fn f1(a0: usize, a1: &'static str, a2: (u8, &'static str)) -> (bool, &'static str) {
    ((true && false), "")
}
fn f2(a0: Option<i32>) -> &'static str {
    if ((match None::<bool> { Some(v13) => 1usize, None => 5usize }) < (3usize)) { show!("yy");
    let mut v14: u8 = 8u8; } else {  }
    ""
}
fn f3(a0: i32) -> Option<i32> {
    (None::<Option<i32>>)?
}
fn f4(a0: bool, a1: Option<bool>) -> &'static str {
    let _ = once(|| Some(("x").len()));
    show!(3u8);
    show!(({ let mut v17: ((&'static str, bool), usize) = (("x", false), 1usize); true }));
    "x"
}
fn f5() -> i32 {
    let mut v19: (usize, i32) = pick(((match Some(1u8) { Some(v18) => 1, None => 6 }) < 0), (0usize, 0), (0usize, 6));
    0
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(4usize, p("x"), (5u8, "yy"));
    show!("f1"); let _ = f1(p(7usize), app(|_| "yy", 1u8), (5u8, "x"));
    show!("f1"); let _ = f1(((7u8) as usize), pick(false, "", "yy"), (8u8, ""));
    show!("f1"); let _ = f1(0usize, (if false { if true { let v3: bool = false;
    show!(7); } else { let v5 = |v4: u8| { Some(false) }; let _ = v5(7u8); let _ = v5(1); } "yy" } else { let _ = (4, true); let v7 = |v6: u8| { for v8 in 0..2u8 { let v9: Option<i32> = None::<i32>;
if true { continue }     let v11 = |v10: u8| { let v12: usize = 8usize; (true, 3usize) }; let _ = v11(3u8); let _ = v11(8); } 6 }; let _ = v7(3u8); let _ = v7(5); "yy" }), (6u8, "x"));
    show!("f2"); let _ = f2((Some(3u8)).map(|v15| 1));
    show!("f2"); let _ = f2(Some(8));
    show!("f2"); let _ = f2(Some(8));
    show!("f2"); let _ = f2(Some(3));
    show!("f3"); let _ = f3(((4 + 5) % 60));
    show!("f3"); let _ = f3(pick(true, 8, 5));
    show!("f3"); let _ = f3(({ let mut v16: u8 = 4u8; 8 }));
    show!("f3"); let _ = f3(((4usize) as i32));
    show!("f4"); let _ = f4(once(|| false), Some(true));
    show!("f4"); let _ = f4((false || false), Some(true));
    show!("f4"); let _ = f4(!false, Some(true));
    show!("f4"); let _ = f4(((3u8) == (1u8)), Some(true));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

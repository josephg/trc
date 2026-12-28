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
fn f0() -> &'static str {
    let _ = (match Some(p("x")) { Some(v1) => (p(""), ((8u8 + 5u8) % 60)), None => (p("yy"), ((8u8 + 2u8) % 60)) });
    if ((if true { let mut v2: &'static str = p(""); true } else { show!(8u8); true }) && false) { show!(false);
    let mut v3: Option<i32> = None::<i32>; } else {  }
    "x"
}
fn f1() -> (u8, bool) {
    (p(0u8), true)
}
fn f2(a0: (u8, u8), a1: Option<u8>, a2: bool) -> i32 {
    (if (false || a2) { 6 } else { 6 })
}
fn f3(a0: bool) -> Option<&'static str> {
    (match (Some(0u8)).map(|v4| 6) { Some(v5) => Some("yy"), None => None::<&'static str> })
}
fn f4(a0: i32, a1: &'static str, a2: (bool, u8)) -> (&'static str, usize) {
    (({ let v6: bool = false; if v6 { return ("yy", 5usize); } "" }), 8usize)
}
fn f5(a0: (u8, bool), a1: i32) -> (bool, u8) {
    if let Some(v12) = ((Some(0u8)).map(|v10| 1u8)).map(|v9| (if false { let mut v11: &'static str = p("x"); (false, 8) } else { show!(f0()); (false, 7) })) { show!((a1 < a1));
    let v14: i32 = pick((a1 < (if false { let mut v13: u8 = risk(((8u8) * 1u8 % 20)); a1 } else { 0 })), a1, ({ a1 })); }
    if let Some(v15) = ({ show!(1usize); Some(6u8) }) { if true { show!(false); } else { if false { return (false, 7u8); } }
    show!(false); }
    (true, 2u8)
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
    show!("f2"); let _ = f2((3u8, 0u8), Some(0u8), true);
    show!("f2"); let _ = f2((2u8, 2u8), Some(7u8), false);
    show!("f2"); let _ = f2((2u8, 7u8), Some(3u8), false);
    show!("f2"); let _ = f2(pick(false, (4u8, 5u8), (4u8, 2u8)), None::<u8>, true);
    show!("f3"); let _ = f3((true && true));
    show!("f3"); let _ = f3(({ false }));
    show!("f3"); let _ = f3(({ false }));
    show!("f3"); let _ = f3((true || true));
    show!("f4"); let _ = f4((match Some(true) { Some(v7) => 8, None => 0 }), "", (false, 7u8));
    show!("f4"); let _ = f4(((3usize) as i32), ({ let v8: (&'static str, &'static str) = ("x", "x"); "x" }), (true, 5u8));
    show!("f4"); let _ = f4(((0 + 6) % 60), "", (true, 6u8));
    show!("f4"); let _ = f4(pick(true, 0, 6), "yy", (false, 1u8));
    show!("f5"); let _ = f5((0u8, false), 6);
    show!("f5"); let _ = f5((7u8, true), 7);
    show!("f5"); let _ = f5((if true { (0u8, true) } else { (6u8, false) }), 5);
    show!("f5"); let _ = f5(({ (1u8, false) }), (8 * 6 % 20));
}

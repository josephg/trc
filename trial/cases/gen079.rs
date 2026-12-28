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
    if let Some(v2) = Some((if true { let v1: bool = false; (true, "") } else { let _ = Some("yy"); (false, "yy") })) { let mut v3: u8 = 0u8;
    if true { return a0; } }
    a0
}
fn f1(a0: u8) -> (bool, u8) {
    show!(({ let v4: usize = ((((6usize) * 5usize % 20) + 1usize) % 60); 4 }));
    (true, 8u8)
}
fn f2() -> Option<i32> {
    if let Some(v8) = (match Some(Some(false)) { Some(v5) => (Some(4u8)).map(|v6| 4usize), None => (match Some(1u8) { Some(v7) => None::<usize>, None => Some(1usize) }) }) { let mut v9: &'static str = "x";
    let mut v10: u8 = 3u8; }
    None::<i32>
}
fn f3() -> u8 {
    let mut v11: &'static str = p("");
    if (false || false) { return pick(true, 6u8, 0u8); }
    5u8
}
fn f4(a0: (bool, u8)) -> u8 {
    f3()
}
fn f5() -> &'static str {
    let mut v20: u8 = (if (match (Some(0u8)).map(|v12| ("x", true)) { Some(v13) => false, None => true }) { let v14: u8 = 0u8; if let Some(v15) = Some(1) { let mut v16: bool = false;
    if let Some(v17) = Some(5) { if let Some(v18) = None::<u8> { if false { return ""; }
    v16 = false; }
    let mut v19: ((u8, usize), bool) = ((4u8, 5usize), true); } } v14 } else { 7u8 });
    ""
}
fn main() {
    show!("f0"); let _ = f0(p(7));
    show!("f0"); let _ = f0((3 * 4 % 20));
    show!("f0"); let _ = f0((if true { 0 } else { let _ = (false, ""); 3 }));
    show!("f0"); let _ = f0((5 * 4 % 20));
    show!("f1"); let _ = f1(pick(true, 5u8, 4u8));
    show!("f1"); let _ = f1(risk(1u8));
    show!("f1"); let _ = f1(pick(false, 0u8, 2u8));
    show!("f1"); let _ = f1(((7u8 + 4u8) % 60));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((false, 7u8));
    show!("f4"); let _ = f4((true, 0u8));
    show!("f4"); let _ = f4((true, 1u8));
    show!("f4"); let _ = f4((false, 8u8));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

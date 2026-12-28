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
fn f0(a0: bool) -> (u8, u8) {
    let mut v2: i32 = (((match Some((2usize, 4usize)) { Some(v1) => 6, None => ((6usize) as i32) }) + 5) % 60);
    (4u8, 2u8)
}
fn f1(a0: bool, a1: i32) -> &'static str {
    let mut v3: bool = a0;
    (if a0 { v3 = false; "x" } else { show!(4u8); let _ = Some(true); "" })
}
fn f2() -> &'static str {
    if ((3usize) < (5usize)) { return p(""); }
    "x"
}
fn f3(a0: bool, a1: bool, a2: usize) -> Option<bool> {
    let mut v9: Option<u8> = (match (Some(Some(1u8)))? { Some(v4) => (Some(4u8)).map(|v5| ((7u8 + v5) % 60)), None => ({ show!((match app(|_| Some(8), 1u8) { Some(v6) => (Some(3u8))?, None => 5u8 })); let v8 = |v7: u8| { show!(""); v7 }; let _ = v8(5u8); let _ = v8(0); Some(7u8) }) });
    Some(true)
}
fn f4() -> (bool, bool) {
    (match Some(("x", "yy")) { Some(v12) => (true, true), None => (false, true) })
}
fn f5() -> Option<&'static str> {
    ((Some(5u8)).map(|v14| 2u8)).map(|v13| "")
}
fn main() {
    show!("f0"); let _ = f0(((3u8) < (7u8)));
    show!("f0"); let _ = f0(((1usize) == (5usize)));
    show!("f0"); let _ = f0(pick(true, false, true));
    show!("f0"); let _ = f0((false || false));
    show!("f1"); let _ = f1(once(|| true), 6);
    show!("f1"); let _ = f1(((4u8) == (3u8)), 1);
    show!("f1"); let _ = f1((false && true), 6);
    show!("f1"); let _ = f1((false || true), 7);
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((false || true), true, 4usize);
    show!("f3"); let _ = f3(((3usize) == (7usize)), true, 2usize);
    show!("f3"); let _ = f3(((7u8) < (0u8)), true, 2usize);
    show!("f3"); let _ = f3((if false { let _ = None::<u8>; false } else { let v10: u8 = 4u8; for v11 in 0..4u8 { show!(false);
if false { continue } } false }), false, 1usize);
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

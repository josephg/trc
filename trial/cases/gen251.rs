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
fn f0(a0: usize) -> u8 {
    5u8
}
fn f1(a0: (usize, u8), a1: u8) -> u8 {
    a1
}
fn f2() -> (usize, bool) {
    if let Some(v5) = ((Some(6u8)).map(|v4| v4)).map(|v3| p("x")) { let mut v8: Option<Option<usize>> = Some((match ({ let mut v6: (i32, bool) = (once(|| p(1)), ((!true) || (false || false))); None::<&'static str> }) { Some(v7) => Some(4usize), None => None::<usize> }));
    let v9: u8 = 8u8; }
    (8usize, false)
}
fn f3(a0: usize, a1: (usize, usize)) -> (usize, bool) {
    (a0, app(|_| false, 0u8))
}
fn f4() -> i32 {
    ((pick(true, 7u8, 3u8)) as i32)
}
fn f5(a0: Option<&'static str>) -> u8 {
    let mut v11: (usize, i32) = (once(|| (match None::<usize> { Some(v10) => 6usize, None => 5usize })), 1);
    4u8
}
fn main() {
    show!("f0"); let _ = f0(((7usize + 8usize) % 60));
    show!("f0"); let _ = f0(("yy").len());
    show!("f0"); let _ = f0(("yy").len());
    show!("f0"); let _ = f0(((6usize + 7usize) % 60));
    show!("f1"); let _ = f1((if true { (5usize, 8u8) } else { let v2 = |v1: u8| { Some(4usize) }; let _ = v2(4u8); let _ = v2(3); (7usize, 1u8) }), 0u8);
    show!("f1"); let _ = f1((4usize, 3u8), 6u8);
    show!("f1"); let _ = f1((5usize, 6u8), (if true { 4u8 } else { 5u8 }));
    show!("f1"); let _ = f1((3usize, 6u8), 5u8);
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(((3usize + 6usize) % 60), (2usize, 8usize));
    show!("f3"); let _ = f3(pick(false, 3usize, 6usize), (5usize, 0usize));
    show!("f3"); let _ = f3(5usize, (0usize, 5usize));
    show!("f3"); let _ = f3(((5usize) * 2usize % 20), (6usize, 5usize));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((Some(8u8)).map(|v12| "yy"));
    show!("f5"); let _ = f5(pick(true, Some(""), Some("")));
    show!("f5"); let _ = f5(Some(""));
    show!("f5"); let _ = f5((if false { show!(3); show!(7usize); Some("x") } else { let v13: usize = 3usize; None::<&'static str> }));
}

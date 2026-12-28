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
fn f0(a0: Option<u8>, a1: bool, a2: u8) -> u8 {
    a2
}
fn f1(a0: usize, a1: &'static str, a2: (usize, bool)) -> i32 {
    let v2: (&'static str, (u8, bool)) = pick(!((6u8) == (3u8)), pick(pick(true, true, true), (if true { ("x", (8u8, false)) } else { if false { return 2; } ("", (5u8, false)) }), ("", (1u8, true))), ("", (3u8, false)));
    1
}
fn f2(a0: (i32, usize)) -> (usize, &'static str) {
    app(|_| (5usize, "yy"), 6u8)
}
fn f3(a0: (bool, u8), a1: (i32, i32)) -> (usize, u8) {
    if (true || false) { return (1usize, 3u8); }
    let mut v5: u8 = (((((match Some(6u8) { Some(v4) => v4, None => 5u8 }) + 7u8) % 60) + 5u8) % 60);
    (4usize, 6u8)
}
fn f4(a0: Option<i32>) -> bool {
    ((6 * 8 % 20) < 4)
}
fn f5() -> i32 {
    ({ if true { return 7; } let v9: Option<(usize, u8)> = Some((2usize, 6u8)); 7 })
}
fn main() {
    show!("f0"); let _ = f0(Some(0u8), ({ false }), 6u8);
    show!("f0"); let _ = f0((if true { Some(3u8) } else { Some(8u8) }), true, 0u8);
    show!("f0"); let _ = f0((None::<u8>).map(|v1| v1), false, 5u8);
    show!("f0"); let _ = f0(once(|| None::<u8>), (4 < 6), 1u8);
    show!("f1"); let _ = f1(pick(true, 8usize, 3usize), "yy", (5usize, false));
    show!("f1"); let _ = f1(0usize, once(|| "yy"), (5usize, true));
    show!("f1"); let _ = f1(app(|_| 1usize, 7u8), p(""), (1usize, false));
    show!("f1"); let _ = f1(p(2usize), p(""), (2usize, true));
    show!("f2"); let _ = f2((match None::<u8> { Some(v3) => (1, 5usize), None => (1, 8usize) }));
    show!("f2"); let _ = f2((6, 6usize));
    show!("f2"); let _ = f2(app(|_| (0, 5usize), 6u8));
    show!("f2"); let _ = f2((2, 3usize));
    show!("f3"); let _ = f3((true, 2u8), (3, 6));
    show!("f3"); let _ = f3((true, 7u8), (6, 2));
    show!("f3"); let _ = f3(({ let v6: Option<usize> = None::<usize>; (false, 8u8) }), (2, 5));
    show!("f3"); let _ = f3((false, 5u8), (2, 1));
    show!("f4"); let _ = f4(({ Some(4) }));
    show!("f4"); let _ = f4((Some(7u8)).map(|v7| 4));
    show!("f4"); let _ = f4(Some(3));
    show!("f4"); let _ = f4((Some(6u8)).map(|v8| 8));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

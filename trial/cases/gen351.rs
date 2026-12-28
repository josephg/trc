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
fn f0(a0: (bool, u8), a1: Option<u8>) -> i32 {
    show!((match Some((if false { false } else { if ((4usize) < (7usize)) { return (match None::<u8> { Some(v1) => 5, None => 4 }); } true })) { Some(v2) => 3u8, None => 4u8 }));
    5
}
fn f1() -> bool {
    if (false || false) { return (true && false); }
    show!(app(|_| (match Some(6u8) { Some(v3) => ((v3 + v3) % 60), None => (match Some(true) { Some(v4) => 1u8, None => 0u8 }) }), 8u8));
    true
}
fn f2(a0: i32, a1: (i32, u8)) -> u8 {
    let mut v8: bool = (if ((p(4u8)) < (1u8)) { ({ if ({ let mut v5: Option<u8> = Some(2u8); true }) { return 7u8; } false }) } else { let mut v6: bool = false; let mut v7: i32 = a0; true });
    5u8
}
fn f3(a0: (&'static str, bool), a1: (usize, u8), a2: (usize, &'static str)) -> i32 {
    (match pick(false, None::<usize>, Some(8usize)) { Some(v9) => 2, None => 4 })
}
fn f4(a0: usize, a1: bool) -> (u8, i32) {
    (match Some((2u8, 2u8)) { Some(v11) => (4u8, 5), None => (1u8, 3) })
}
fn f5() -> usize {
    ({ show!(false); "x" }).len()
}
fn main() {
    show!("f0"); let _ = f0((true, 3u8), Some(6u8));
    show!("f0"); let _ = f0(once(|| (false, 6u8)), Some(6u8));
    show!("f0"); let _ = f0((true, 4u8), Some(7u8));
    show!("f0"); let _ = f0((true, 4u8), Some(6u8));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((7 * 5 % 20), (8, 6u8));
    show!("f2"); let _ = f2(f0((true, 6u8), None::<u8>), (2, 6u8));
    show!("f2"); let _ = f2(2, (2, 1u8));
    show!("f2"); let _ = f2(pick(false, 0, 1), (5, 5u8));
    show!("f3"); let _ = f3((if true { show!(3usize); ("", true) } else { let mut v10: u8 = 5u8; ("yy", false) }), (5usize, 8u8), (6usize, "x"));
    show!("f3"); let _ = f3(("yy", false), (7usize, 1u8), (5usize, "x"));
    show!("f3"); let _ = f3(("", false), (8usize, 0u8), (4usize, ""));
    show!("f3"); let _ = f3(("yy", false), (6usize, 5u8), (1usize, ""));
    show!("f4"); let _ = f4(((4usize) * 1usize % 20), (5 == 5));
    show!("f4"); let _ = f4(((1usize) * 5usize % 20), (true || true));
    show!("f4"); let _ = f4(p(0usize), (false && false));
    show!("f4"); let _ = f4((match Some(7u8) { Some(v12) => 5usize, None => 5usize }), true);
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

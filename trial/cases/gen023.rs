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
fn f0() -> usize {
    let mut v4: bool = ((pick((false || false), (match None::<&'static str> { Some(v1) => true, None => true }), pick(true, false, false))) && (!({ let v2: ((&'static str, bool), i32) = (("x", false), 6); for v3 in 0..3u8 { let _ = Some(true);
    show!(0u8); } true })));
    8usize
}
fn f1(a0: Option<&'static str>, a1: (u8, &'static str), a2: u8) -> u8 {
    let mut v6: (bool, u8) = pick((({ 4usize }) < (p(4usize))), (pick(true, false, false), pick(false, a2, a2)), (match None::<u8> { Some(v5) => (false, 5u8), None => (false, 4u8) }));
    a2
}
fn f2(a0: u8, a1: bool) -> &'static str {
    let mut v9: &'static str = p("x");
    v9 = app(|_| ({ let mut v10: (Option<u8>, u8) = (app(|_| ({ None::<u8> }), 7u8), 7u8); "" }), 6u8);
    v9
}
fn f3(a0: (u8, bool), a1: bool) -> i32 {
    let _ = ((if a1 { a1 } else { a1 }), p("x"));
    let mut v15: ((u8, u8), (u8, usize)) = (match (match Some(8usize) { Some(v12) => Some(7usize), None => (None::<u8>).map(|v13| 6usize) }) { Some(v14) => (pick(true, (1u8, 5u8), (7u8, 4u8)), (1u8, 8usize)), None => ((3u8, 4u8), (4u8, 2usize)) });
    2
}
fn f4(a0: u8, a1: usize, a2: (u8, usize)) -> &'static str {
    if (match Some(3usize) { Some(v16) => false, None => false }) { return p(""); }
    p("")
}
fn f5() -> usize {
    let mut v20: Option<Option<i32>> = (match ({ Some(2u8) }).map(|v18| 7u8) { Some(v19) => None::<Option<i32>>, None => Some(Some(5)) });
    3usize
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(Some("x"), (if true { let mut v7: i32 = 0; (8u8, "") } else { let _ = (5u8, false); (8u8, "x") }), 3u8);
    show!("f1"); let _ = f1(({ Some("yy") }), once(|| (7u8, "")), 4u8);
    show!("f1"); let _ = f1(app(|_| None::<&'static str>, 3u8), (8u8, ""), 7u8);
    show!("f1"); let _ = f1((Some(4u8)).map(|v8| "yy"), (4u8, ""), 5u8);
    show!("f2"); let _ = f2((6 as u8), (match Some(1u8) { Some(v11) => true, None => false }));
    show!("f2"); let _ = f2((1 as u8), (false || true));
    show!("f2"); let _ = f2(pick(false, 1u8, 8u8), true);
    show!("f2"); let _ = f2(((8usize) as u8), (0 == 2));
    show!("f3"); let _ = f3((7u8, false), ((2usize) < (1usize)));
    show!("f3"); let _ = f3((5u8, false), false);
    show!("f3"); let _ = f3((3u8, true), false);
    show!("f3"); let _ = f3((5u8, false), false);
    show!("f4"); let _ = f4(((5u8 + 4u8) % 60), 7usize, (6u8, 8usize));
    show!("f4"); let _ = f4((if true { 4u8 } else { let v17: bool = true; 2u8 }), 5usize, (6u8, 1usize));
    show!("f4"); let _ = f4(p(2u8), 5usize, (2u8, 3usize));
    show!("f4"); let _ = f4(f1(None::<&'static str>, (6u8, ""), 6u8), 3usize, (2u8, 0usize));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

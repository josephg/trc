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
fn f0() -> i32 {
    ((p(6) + 7) % 60)
}
fn f1(a0: &'static str, a1: usize, a2: u8) -> (u8, i32) {
    show!(app(|_| ((pick(true, a2, 0u8)) < a2), 2u8));
    if pick(false, false, true) { return (if true { let mut v4: bool = once(|| (if (match Some("yy") { Some(v1) => true, None => false }) { (match Some("x") { Some(v2) => false, None => true }) } else { (match Some(4) { Some(v3) => false, None => true }) })); (5u8, 3) } else { if ((pick(true, 0usize, 1usize)) == (pick(true, 4usize, a1))) { show!(a2);
    let _ = app(|_| (a2, a2), 5u8); } let _ = Some(a1); (1u8, 6) }); }
    for v5 in 0..4u8 { show!(v5);
    let mut v6: (u8, Option<u8>) = (pick(true, 8u8, 0u8), Some(8u8)); }
    (5u8, 4)
}
fn f2(a0: Option<bool>) -> (u8, u8) {
    show!((if ((pick(false, false, true)) && (app(|_| true, 5u8))) { let v9: bool = !(if (false || true) { (true && true) } else { let mut v8: bool = ((0usize) < ((p("x")).len())); if v8 { return (3u8, 7u8); } (1 < 4) }); if let Some(v11) = (Some(1u8)).map(|v10| once(|| "x")) { let mut v12: u8 = 6u8;
    let v13: usize = pick(v9, (if v9 { 5usize } else { (8 as usize) }), (v12 as usize)); } ({ show!(true); if v9 { return (3u8, 4u8); } true }) } else { true }));
    (2u8, 7u8)
}
fn f3(a0: u8, a1: Option<&'static str>, a2: usize) -> &'static str {
    let v15: u8 = app(|_| risk((3 as u8)), 8u8);
    let mut v16: &'static str = p("x");
    if (match Some(true) { Some(v17) => true, None => false }) { return v16; }
    v16
}
fn f4(a0: u8) -> usize {
    if ((8usize) < (6usize)) { return ("yy").len(); }
    if let Some(v21) = Some((a0 as i32)) { let mut v23: Option<usize> = (app(|_| Some(a0), 3u8)).map(|v22| (((3usize + 6usize) % 60) * 4usize % 20)); }
    8usize
}
fn f5(a0: u8, a1: u8, a2: i32) -> (usize, usize) {
    (if app(|_| true, 3u8) { (3usize, 1usize) } else { for v24 in 0..2u8 { for v25 in 0..4u8 {  }
    let mut v26: bool = true; } let mut v27: bool = true; (3usize, 6usize) })
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(app(|_| "yy", 5u8), (match Some(2u8) { Some(v7) => 1usize, None => 5usize }), 4u8);
    show!("f1"); let _ = f1(p("yy"), 5usize, 5u8);
    show!("f1"); let _ = f1(p("x"), p(2usize), 0u8);
    show!("f1"); let _ = f1(once(|| ""), app(|_| 7usize, 3u8), 8u8);
    show!("f2"); let _ = f2((Some(2u8)).map(|v14| false));
    show!("f2"); let _ = f2(Some(true));
    show!("f2"); let _ = f2(Some(true));
    show!("f2"); let _ = f2(Some(true));
    show!("f3"); let _ = f3(({ let v18: (bool, u8) = (true, 1u8); 5u8 }), Some(""), 5usize);
    show!("f3"); let _ = f3((8 as u8), Some(""), 0usize);
    show!("f3"); let _ = f3(p(2u8), (if false { let v19: bool = true; Some("") } else { None::<&'static str> }), 6usize);
    show!("f3"); let _ = f3(((4u8) * 8u8 % 20), (Some(8u8)).map(|v20| ""), 3usize);
    show!("f4"); let _ = f4(((6u8) * 5u8 % 20));
    show!("f4"); let _ = f4((if false { show!(2u8); 3u8 } else { 2u8 }));
    show!("f4"); let _ = f4(3u8);
    show!("f4"); let _ = f4(0u8);
    show!("f5"); let _ = f5((match None::<i32> { Some(v28) => 0u8, None => 6u8 }), 5u8, 5);
    show!("f5"); let _ = f5(((8usize) as u8), ((4u8) * 2u8 % 20), 0);
    show!("f5"); let _ = f5(((2u8 + 4u8) % 60), 3u8, 6);
    show!("f5"); let _ = f5(risk(4u8), ((3u8 + 1u8) % 60), 7);
}

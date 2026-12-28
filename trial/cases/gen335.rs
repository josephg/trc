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
fn f0(a0: u8, a1: u8) -> u8 {
    for v1 in 0..2u8 { show!(p(7u8));
    let mut v2: i32 = 6; }
    5u8
}
fn f1(a0: (usize, u8)) -> (&'static str, u8) {
    let mut v6: (Option<&'static str>, Option<bool>) = (({ (match Some((false, 1u8)) { Some(v4) => None::<&'static str>, None => Some("yy") }) }), ({ (Some(2u8)).map(|v5| false) }));
    let v8 = |v7: u8| { for v9 in 0..2u8 { let v10: &'static str = p("x");
    let _ = pick((if (false && false) { let v12 = |v11: u8| { show!(({ (((match None::<bool> { Some(v13) => 8usize, None => 8usize }) + ((0usize + 8usize) % 60)) % 60) })); show!(6u8); ((({ 6usize }) + ((8u8) as usize)) % 60) }; let _ = v12(3u8); let _ = v12(0); (false || true) } else { let mut v14: &'static str = v10; let mut v15: u8 = v9; false }), (5u8, "yy"), (2u8, "")); } false }; let _ = v8(8u8); let _ = v8(6);
    ("x", 1u8)
}
fn f2(a0: Option<usize>, a1: u8, a2: bool) -> bool {
    a2
}
fn f3(a0: i32, a1: &'static str) -> u8 {
    if f2(None::<usize>, p(0u8), true) { let _ = None::<usize>;
    let mut v17: Option<bool> = None::<bool>; } else { for v18 in 0..3u8 { show!(2usize);
if true { break } } }
    0u8
}
fn f4(a0: &'static str) -> u8 {
    show!(!(f2(Some(6usize), risk(1u8), !false)));
    let _ = Some(((p(3u8)) == (6u8)));
    5u8
}
fn f5(a0: Option<bool>, a1: i32) -> &'static str {
    ({ if true { return ""; } "x" })
}
fn main() {
    show!("f0"); let _ = f0(({ let _ = Some(false); let mut v3: i32 = 2; 3u8 }), 6u8);
    show!("f0"); let _ = f0(((0u8 + 2u8) % 60), 4u8);
    show!("f0"); let _ = f0(((6u8 + 5u8) % 60), 6u8);
    show!("f0"); let _ = f0(({ 1u8 }), ((6usize) as u8));
    show!("f1"); let _ = f1((1usize, 0u8));
    show!("f1"); let _ = f1((3usize, 5u8));
    show!("f1"); let _ = f1(({ show!(1usize); (0usize, 3u8) }));
    show!("f1"); let _ = f1(once(|| (2usize, 8u8)));
    show!("f2"); let _ = f2(Some(0usize), app(|_| 6u8, 6u8), true);
    show!("f2"); let _ = f2(Some(2usize), 2u8, true);
    show!("f2"); let _ = f2(({ let _ = (0u8, 7u8); Some(0usize) }), 5u8, true);
    show!("f2"); let _ = f2((None::<u8>).map(|v16| 6usize), 2u8, false);
    show!("f3"); let _ = f3(((7usize) as i32), (match Some("x") { Some(v19) => "", None => "x" }));
    show!("f3"); let _ = f3(app(|_| 1, 6u8), once(|| ""));
    show!("f3"); let _ = f3(((7usize) as i32), pick(true, "yy", "x"));
    show!("f3"); let _ = f3(((4 + 0) % 60), "x");
    show!("f4"); let _ = f4(p(""));
    show!("f4"); let _ = f4((match Some(6usize) { Some(v20) => "x", None => "" }));
    show!("f4"); let _ = f4(p("x"));
    show!("f4"); let _ = f4(p("x"));
    show!("f5"); let _ = f5(Some(true), pick(true, 3, 0));
    show!("f5"); let _ = f5(Some(false), once(|| 0));
    show!("f5"); let _ = f5(({ let mut v21: &'static str = "x"; Some(false) }), 4);
    show!("f5"); let _ = f5(app(|_| None::<bool>, 3u8), app(|_| 1, 6u8));
}

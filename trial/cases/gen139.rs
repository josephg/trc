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
    app(|_| 2, 5u8)
}
fn f1(a0: usize, a1: u8, a2: i32) -> bool {
    show!(7);
    let mut v1: u8 = ((a1 + p(a1)) % 60);
    let mut v3: u8 = pick(((("yy").len()) < (match Some("") { Some(v2) => a0, None => a0 })), ((pick(true, a1, v1)) * 8u8 % 20), v1);
    show!(v1);
    let mut v4: i32 = a2;
    if (if true { if (v4 == ((v4 + { v4 = v4; v4 }) % 90)) { v1 = (v1 + ((4u8 + a1) % 60)) % 50;
    for v5 in 0..3u8 { v1 = a1;
if ((0usize) == (2usize)) { continue }     show!(p("yy")); } } for v6 in 0..4u8 { for v7 in 0..3u8 { let v9 = |v8: u8| { 6usize }; let _ = v9(5u8); let _ = v9(8);
if false { break }     show!("yy"); }
    let v11 = |v10: u8| { 0 }; let _ = v11(6u8); let _ = v11(6); } true } else { true }) { return false; }
    true
}
fn f2() -> u8 {
    show!(({ let v13: (&'static str, bool) = ("yy", false); 2u8 }));
    0u8
}
fn f3(a0: &'static str) -> &'static str {
    let mut v14: i32 = p(((1 as u8) as i32));
    let v17: Option<bool> = pick(((p(1u8)) < (pick(true, 4u8, 0u8))), Some((match Some("x") { Some(v15) => false, None => false })), pick(((6u8) < (2u8)), (Some(1u8)).map(|v16| true), Some(false)));
    a0
}
fn f4(a0: (&'static str, &'static str), a1: (i32, u8)) -> bool {
    let mut v18: u8 = 8u8;
    let v23: &'static str = (if (if ((0usize) < (7usize)) { (1 < 6) } else { let _ = ({ let v19: u8 = 8u8; if true { v18 = 6u8;
    for v20 in 0..4u8 { let _ = ("yy", "x");
if true { continue }     let _ = Some(8usize); } } else { let mut v21: u8 = 7u8; } (2u8, 1usize) }); false }) { "yy" } else { let mut v22: bool = true; "x" });
    true
}
fn f5(a0: u8) -> usize {
    pick((a0 < a0), 8usize, 3usize)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(("yy").len(), risk(5u8), 1);
    show!("f1"); let _ = f1(p(3usize), app(|_| 5u8, 1u8), 7);
    show!("f1"); let _ = f1((if true { 8usize } else { let v12: u8 = 2u8; let _ = ("yy", 0u8); 7usize }), 7u8, 5);
    show!("f1"); let _ = f1(p(4usize), ((7u8 + 8u8) % 60), 8);
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(pick(false, "x", "yy"));
    show!("f3"); let _ = f3(pick(false, "yy", "yy"));
    show!("f3"); let _ = f3(p("x"));
    show!("f3"); let _ = f3(p("x"));
    show!("f4"); let _ = f4(("", "x"), (if false { (3, 2u8) } else { (0, 6u8) }));
    show!("f4"); let _ = f4(("", "x"), (6, 8u8));
    show!("f4"); let _ = f4((if true { let v25 = |v24: u8| { None::<&'static str> }; let _ = v25(0u8); let _ = v25(8); if true { let mut v26: usize = 2usize;
    for v27 in 0..3u8 { let _ = ("x", 4);
if false { break }     let v28: ((usize, usize), usize) = ((7usize, 7usize), 0usize); } } else { show!(8); } ("yy", "yy") } else { let v30 = |v29: u8| { 7usize }; let _ = v30(2u8); let _ = v30(2); ("", "x") }), (3, 6u8));
    show!("f4"); let _ = f4(("x", ""), (8, 6u8));
    show!("f5"); let _ = f5(((8usize) as u8));
    show!("f5"); let _ = f5(p(0u8));
    show!("f5"); let _ = f5(app(|_| 6u8, 6u8));
    show!("f5"); let _ = f5(((7u8 + 7u8) % 60));
}

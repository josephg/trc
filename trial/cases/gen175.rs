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
fn f0(a0: usize, a1: (usize, bool), a2: i32) -> i32 {
    for v1 in 0..4u8 { let mut v2: u8 = ((6u8 + v1) % 60);
    let v4 = |v3: u8| { true }; let _ = v4(5u8); let _ = v4(3); }
    a2
}
fn f1(a0: Option<&'static str>, a1: u8) -> u8 {
    let v13 = |v12: u8| { p("x") }; let _ = v13(6u8); let _ = v13(6);
    let mut v14: bool = !(pick(app(|_| true, 1u8), !true, (if false { true } else { false })));
    let v15: u8 = a1;
    if let Some(v18) = ((Some(0u8)).map(|v17| v15)).map(|v16| risk(a1)) { if v14 { v14 = v14;
    v14 = v14; } else { v14 = (v14 && true); }
    for v19 in 0..4u8 { for v20 in 0..2u8 { show!(((1usize) * 0usize % 20));
if true { break } }
if true { continue }     if v14 { for v21 in 0..2u8 { let mut v22: &'static str = "x";
    if let Some(v23) = Some((5u8, "")) { for v24 in 0..4u8 { let v25: u8 = 1u8;
if false { continue }     let v26: i32 = 3; }
    let v27: bool = true; } }
    show!("x"); } } }
    0u8
}
fn f2() -> &'static str {
    p("x")
}
fn f3() -> i32 {
    if app(|_| pick(true, true, true), 8u8) { let v32 = |v31: u8| { let _ = ("", true); let mut v33: i32 = 3; ("", 3u8) }; let _ = v32(1u8); let _ = v32(1); }
    5
}
fn f4() -> bool {
    let v36: (i32, u8) = (match Some((match Some((6usize, 7usize)) { Some(v34) => 6usize, None => 7usize })) { Some(v35) => (4, 3u8), None => (2, 6u8) });
    false
}
fn f5(a0: u8) -> u8 {
    let v37: usize = ({ show!(8usize); 1usize });
    3u8
}
fn main() {
    show!("f0"); let _ = f0(({ if false { let v5: u8 = 1u8;
    let v6: u8 = 8u8; } show!(3u8); 3usize }), (1usize, true), 2);
    show!("f0"); let _ = f0(("").len(), (1usize, true), 7);
    show!("f0"); let _ = f0(("x").len(), ({ for v7 in 0..3u8 { show!(2usize);
if false { continue }     let mut v8: i32 = 2; } for v9 in 0..3u8 { let mut v10: i32 = 0;
if true { break }     let mut v11: bool = false; } (8usize, true) }), 3);
    show!("f0"); let _ = f0(pick(true, 1usize, 6usize), (5usize, true), 6);
    show!("f1"); let _ = f1(pick(true, Some(""), Some("yy")), 7u8);
    show!("f1"); let _ = f1(Some("yy"), (0 as u8));
    show!("f1"); let _ = f1(pick(true, Some(""), None::<&'static str>), 2u8);
    show!("f1"); let _ = f1(Some("yy"), (if true { let v29 = |v28: u8| { 6u8 }; let _ = v29(4u8); let _ = v29(8); 1u8 } else { let v30: i32 = 5; 1u8 }));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(p(6u8));
    show!("f5"); let _ = f5(app(|_| 3u8, 0u8));
    show!("f5"); let _ = f5(risk(7u8));
    show!("f5"); let _ = f5(((7u8 + 8u8) % 60));
}

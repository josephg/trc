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
fn f0(a0: u8, a1: (usize, i32), a2: u8) -> u8 {
    let mut v5: Option<u8> = Some((if (2 < 6) { if let Some(v2) = (Some(2u8)).map(|v1| ("").len()) { let mut v3: (u8, bool) = (a2, true);
    let mut v4: u8 = a0; } a2 } else { 5u8 }));
    a0
}
fn f1(a0: i32, a1: Option<&'static str>) -> u8 {
    for v6 in 0..3u8 { for v7 in 0..2u8 { if true { break }     if false { if let Some(v8) = Some(0) { let _ = (7usize, "yy");
    let v10 = |v9: u8| { 4u8 }; let _ = v10(4u8); let _ = v10(7); }
    if false { if let Some(v11) = None::<(&'static str, u8)> { let mut v12: u8 = 0u8;
    if true { show!("x"); } }
    let v14 = |v13: u8| { (0u8, true) }; let _ = v14(7u8); let _ = v14(6); } else { show!(4u8); } } else {  } }
if false { break } }
    0u8
}
fn f2() -> (i32, usize) {
    ((7 * 5 % 20), 0usize)
}
fn f3(a0: u8, a1: i32, a2: bool) -> &'static str {
    p("yy")
}
fn f4(a0: Option<i32>, a1: &'static str) -> bool {
    ((3usize) < ({ show!(5); 1usize }))
}
fn f5(a0: &'static str) -> usize {
    p(({ let mut v22: usize = 7usize; let mut v23: Option<i32> = Some(6); v22 }))
}
fn main() {
    show!("f0"); let _ = f0(risk(6u8), (3usize, 8), 6u8);
    show!("f0"); let _ = f0(risk(5u8), (5usize, 3), 3u8);
    show!("f0"); let _ = f0((8 as u8), (6usize, 1), 4u8);
    show!("f0"); let _ = f0(((4u8) * 5u8 % 20), app(|_| (6usize, 5), 1u8), 3u8);
    show!("f1"); let _ = f1(p(5), Some("x"));
    show!("f1"); let _ = f1(((8 + 1) % 60), Some(""));
    show!("f1"); let _ = f1(((7 + 1) % 60), None::<&'static str>);
    show!("f1"); let _ = f1(pick(false, 2, 0), Some(""));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((match Some(7u8) { Some(v15) => v15, None => 8u8 }), 3, false);
    show!("f3"); let _ = f3(pick(false, 4u8, 0u8), 0, false);
    show!("f3"); let _ = f3((0 as u8), 8, false);
    show!("f3"); let _ = f3(((1u8 + 5u8) % 60), 0, true);
    show!("f4"); let _ = f4(Some(8), (if false { let v16: Option<(i32, u8)> = Some((4, 1u8)); let v18 = |v17: u8| { "x" }; let _ = v18(8u8); let _ = v18(3); "" } else { show!(7u8); "" }));
    show!("f4"); let _ = f4((None::<u8>).map(|v19| 3), "");
    show!("f4"); let _ = f4((Some(8u8)).map(|v20| 2), "x");
    show!("f4"); let _ = f4((None::<u8>).map(|v21| 0), "");
    show!("f5"); let _ = f5(p("yy"));
    show!("f5"); let _ = f5(f3(5u8, 2, true));
    show!("f5"); let _ = f5((match Some(("x", 3)) { Some(v24) => "yy", None => "x" }));
    show!("f5"); let _ = f5(f3(6u8, 0, false));
}

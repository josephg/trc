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
fn f0(a0: u8) -> u8 {
    if let Some(v2) = ({ for v1 in 0..3u8 { show!("yy");
if true { break } } Some(8u8) }) { if let Some(v3) = Some(4u8) { let v4: &'static str = "x";
    show!(false); }
    let v6 = |v5: u8| { v5 }; let _ = v6(3u8); let _ = v6(3); }
    4u8
}
fn f1(a0: Option<&'static str>, a1: &'static str) -> u8 {
    ({ let mut v8: usize = a1.len(); 5u8 })
}
fn f2(a0: (usize, bool), a1: Option<bool>) -> &'static str {
    p("")
}
fn f3(a0: (usize, bool), a1: bool) -> usize {
    let v10: u8 = ({ let v9: Option<bool> = Some(true); 7u8 });
    8usize
}
fn f4() -> u8 {
    let v12 = |v11: u8| { if (((6usize) < (7usize)) && (v11 == v11)) { show!(app(|_| 0usize, 1u8));
    let v13: u8 = v11; } else { if ((once(|| true)) || (if true { let v14: u8 = v11; false } else { for v15 in 0..3u8 { let v16: Option<(usize, usize)> = None::<(usize, usize)>;
    let mut v17: i32 = 3; } show!(8); true })) { for v18 in 0..3u8 { let _ = (5usize, "");
    show!(v11); } } else { for v19 in 0..2u8 { show!(""); } } } let v20: bool = true; v11 }; let _ = v12(3u8); let _ = v12(6);
    8u8
}
fn f5(a0: u8) -> Option<bool> {
    if (None::<bool>)? { return (Some(1u8)).map(|v21| false); }
    show!(p(""));
    show!(f3((({ 5usize }), (None::<bool>)?), app(|_| true, 5u8)));
    Some(true)
}
fn main() {
    show!("f0"); let _ = f0((match Some(("x", 7u8)) { Some(v7) => 3u8, None => 4u8 }));
    show!("f0"); let _ = f0(((3u8 + 1u8) % 60));
    show!("f0"); let _ = f0(((3u8 + 8u8) % 60));
    show!("f0"); let _ = f0(p(8u8));
    show!("f1"); let _ = f1(Some("x"), p("x"));
    show!("f1"); let _ = f1((if true { None::<&'static str> } else { show!(1u8); Some("x") }), "x");
    show!("f1"); let _ = f1(Some(""), p("x"));
    show!("f1"); let _ = f1(app(|_| Some("yy"), 4u8), p(""));
    show!("f2"); let _ = f2((5usize, false), Some(false));
    show!("f2"); let _ = f2((2usize, true), None::<bool>);
    show!("f2"); let _ = f2((1usize, false), Some(true));
    show!("f2"); let _ = f2((8usize, false), Some(true));
    show!("f3"); let _ = f3((7usize, true), false);
    show!("f3"); let _ = f3((4usize, false), true);
    show!("f3"); let _ = f3(pick(true, (2usize, true), (3usize, false)), false);
    show!("f3"); let _ = f3((3usize, true), false);
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(risk(3u8));
    show!("f5"); let _ = f5((match Some("") { Some(v22) => 4u8, None => 5u8 }));
    show!("f5"); let _ = f5(once(|| 4u8));
    show!("f5"); let _ = f5(({ for v23 in 0..3u8 { let _ = (1, 4usize);
if true { break }     let mut v24: i32 = 7; } let mut v25: i32 = 4; 4u8 }));
}

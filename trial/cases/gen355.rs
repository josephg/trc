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
    let v1: u8 = ((risk(((3usize) as u8))) * 2u8 % 20);
    let v3 = |v2: u8| { show!(app(|_| p((match Some(2) { Some(v4) => v4, None => 0 })), 4u8)); 1u8 }; let _ = v3(8u8); let _ = v3(0);
    7usize
}
fn f1(a0: bool, a1: Option<&'static str>, a2: u8) -> u8 {
    p(risk(7u8))
}
fn f2(a0: &'static str, a1: bool) -> i32 {
    (if a1 { if let Some(v5) = None::<u8> { let v6: u8 = 1u8;
    if false { return 6; } } 5 } else { let v7: Option<u8> = Some(5u8); 7 })
}
fn f3() -> u8 {
    let v10 = |v9: u8| { (app(|_| v9, 4u8), (match Some(4u8) { Some(v11) => "x", None => "x" })) }; let _ = v10(5u8); let _ = v10(2);
    ({ pick(false, 2u8, 7u8) })
}
fn f4() -> u8 {
    risk(risk(7u8))
}
fn f5(a0: usize) -> Option<i32> {
    let v12: (u8, i32) = (pick(!false, 4u8, 8u8), 8);
    Some(6)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((false && true), Some("x"), 3u8);
    show!("f1"); let _ = f1((if true { true } else { show!(false); true }), Some(""), 0u8);
    show!("f1"); let _ = f1(((2u8) == (4u8)), Some("yy"), 2u8);
    show!("f1"); let _ = f1((true || false), Some("x"), 3u8);
    show!("f2"); let _ = f2(pick(true, "yy", "x"), false);
    show!("f2"); let _ = f2(p("x"), (match Some(6usize) { Some(v8) => true, None => true }));
    show!("f2"); let _ = f2(pick(true, "yy", "x"), true);
    show!("f2"); let _ = f2(p("x"), once(|| false));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((match Some(6) { Some(v13) => 4usize, None => 5usize }));
    show!("f5"); let _ = f5(p(2usize));
    show!("f5"); let _ = f5((if false { let v15 = |v14: u8| { show!("yy"); show!(v14); (false, true) }; let _ = v15(5u8); let _ = v15(2); 6usize } else { let mut v16: ((u8, &'static str), i32) = ((3u8, "x"), 1); 3usize }));
    show!("f5"); let _ = f5((0 as usize));
}

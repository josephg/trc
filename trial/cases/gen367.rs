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
fn f0(a0: &'static str, a1: i32) -> u8 {
    (((2u8 + 3u8) % 60) * 7u8 % 20)
}
fn f1(a0: (bool, usize), a1: &'static str, a2: Option<i32>) -> i32 {
    show!(once(|| pick(((0usize) == (3usize)), true, true)));
    1
}
fn f2() -> u8 {
    for v5 in 0..2u8 { show!(pick(app(|_| true, 1u8), 3usize, 0usize));
    if false { show!(true); } else { show!("yy"); } }
    0u8
}
fn f3() -> &'static str {
    (match (Some(6u8)).map(|v6| 3) { Some(v7) => "yy", None => "" })
}
fn f4() -> &'static str {
    p("")
}
fn f5(a0: &'static str, a1: (&'static str, u8)) -> &'static str {
    show!(1usize);
    if let Some(v8) = Some((6u8, "yy")) { let v10 = |v9: u8| { (false, ((7 + 2) % 60)) }; let _ = v10(2u8); let _ = v10(8);
    let v11: u8 = 6u8; }
    a0
}
fn main() {
    show!("f0"); let _ = f0(({ "" }), 6);
    show!("f0"); let _ = f0((match Some(2u8) { Some(v1) => "yy", None => "" }), 3);
    show!("f0"); let _ = f0(p("x"), ((7 + 3) % 60));
    show!("f0"); let _ = f0(p("yy"), (if true { let mut v2: Option<bool> = None::<bool>; let mut v3: (&'static str, Option<&'static str>) = ("x", None::<&'static str>); 3 } else { show!(4usize); 3 }));
    show!("f1"); let _ = f1((true, 8usize), "", Some(0));
    show!("f1"); let _ = f1((true, 6usize), "yy", Some(3));
    show!("f1"); let _ = f1((true, 3usize), "x", Some(8));
    show!("f1"); let _ = f1((match Some((7usize, true)) { Some(v4) => (true, 0usize), None => (true, 2usize) }), "x", Some(6));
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
    show!("f5"); let _ = f5(once(|| "yy"), app(|_| ("", 6u8), 0u8));
    show!("f5"); let _ = f5(pick(false, "", "yy"), ("yy", 2u8));
    show!("f5"); let _ = f5(p("x"), ("", 1u8));
    show!("f5"); let _ = f5((if false { let v13 = |v12: u8| { let _ = (8usize, true); let mut v14: (i32, &'static str) = (3, "x"); (4usize, 1) }; let _ = v13(6u8); let _ = v13(2); let v15: u8 = 1u8; "yy" } else { "yy" }), ("", 2u8));
}

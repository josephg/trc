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
fn f0(a0: u8, a1: (i32, u8)) -> u8 {
    a0
}
fn f1() -> i32 {
    show!(((0 + 4) % 60));
    let _ = ((match Some(true) { Some(v2) => true, None => true }), once(|| 1u8));
    7
}
fn f2(a0: u8) -> u8 {
    let mut v4: (i32, usize) = (({ let mut v3: (bool, &'static str) = (false, "x"); 6 }), 4usize);
    3u8
}
fn f3(a0: Option<u8>, a1: usize) -> (&'static str, i32) {
    if ((pick(true, 5u8, 2u8)) == ((7u8) * 4u8 % 20)) { if let Some(v6) = None::<u8> { let v8 = |v7: u8| { "yy" }; let _ = v8(8u8); let _ = v8(4);
    let mut v9: (usize, Option<i32>) = (5usize, None::<i32>); }
    let mut v10: bool = false; }
    ("yy", 5)
}
fn f4() -> u8 {
    let v13: u8 = ((risk((if false { 0u8 } else { show!(app(|_| pick(false, "", "yy"), 0u8)); 8u8 }))) * 0u8 % 20);
    let mut v17: (&'static str, Option<bool>) = ((match (if true { None::<&'static str> } else { show!(6usize); Some("") }) { Some(v14) => v14, None => p("yy") }), ({ if pick(false, true, false) { return 0u8; } let mut v16: u8 = 7u8; Some(2u8) }).map(|v15| false));
    v13
}
fn f5(a0: u8, a1: i32, a2: i32) -> (usize, u8) {
    let v18: u8 = ({ ((a0 as i32) as u8) });
    (6usize, 4u8)
}
fn main() {
    show!("f0"); let _ = f0(((3u8) * 7u8 % 20), app(|_| (3, 7u8), 7u8));
    show!("f0"); let _ = f0(0u8, (7, 7u8));
    show!("f0"); let _ = f0(({ 1u8 }), (0, 5u8));
    show!("f0"); let _ = f0(p(2u8), (match Some(None::<bool>) { Some(v1) => (8, 1u8), None => (4, 1u8) }));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(risk(0u8));
    show!("f2"); let _ = f2(((1u8 + 3u8) % 60));
    show!("f2"); let _ = f2((match None::<usize> { Some(v5) => 0u8, None => 5u8 }));
    show!("f2"); let _ = f2(p(6u8));
    show!("f3"); let _ = f3((if true { Some(2u8) } else { Some(6u8) }), 2usize);
    show!("f3"); let _ = f3(None::<u8>, ({ let mut v11: bool = false; 2usize }));
    show!("f3"); let _ = f3((Some(1u8)).map(|v12| v12), 4usize);
    show!("f3"); let _ = f3(Some(1u8), 1usize);
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(((3u8) * 2u8 % 20), (if true { let mut v19: Option<(u8, i32)> = Some((4u8, 0)); let mut v20: i32 = 5; 1 } else { 4 }), 1);
    show!("f5"); let _ = f5((if false { 8u8 } else { 4u8 }), 7, 6);
    show!("f5"); let _ = f5(pick(false, 3u8, 6u8), 6, 8);
    show!("f5"); let _ = f5(((1u8 + 4u8) % 60), 8, 7);
}

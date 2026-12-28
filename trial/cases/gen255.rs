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
fn f0(a0: u8) -> usize {
    p(((8usize + 1usize) % 60))
}
fn f1(a0: usize, a1: usize) -> (i32, bool) {
    (if ({ false }) { (1, true) } else { (4, true) })
}
fn f2(a0: &'static str) -> &'static str {
    show!(8u8);
    let v3: (u8, bool) = (0u8, ((6usize) < (3usize)));
    let mut v4: usize = ((once(|| ((5usize + 8usize) % 60))) * 3usize % 20);
    let mut v5: usize = v4;
    show!(v4);
    let mut v7: (u8, u8) = (match Some((v5 as u8)) { Some(v6) => once(|| (v6, v6)), None => (4u8, risk(0u8)) });
    v4 = (p("")).len();
    p("yy")
}
fn f3(a0: bool, a1: (u8, u8)) -> &'static str {
    if a0 { if a0 { return "yy"; } } else {  }
    "x"
}
fn f4(a0: (&'static str, u8), a1: (u8, u8), a2: &'static str) -> i32 {
    (((3u8 + 0u8) % 60) as i32)
}
fn f5(a0: u8, a1: u8, a2: u8) -> i32 {
    once(|| ({ let mut v9: usize = 7usize; show!("yy"); 3 }))
}
fn main() {
    show!("f0"); let _ = f0((7 as u8));
    show!("f0"); let _ = f0(risk(1u8));
    show!("f0"); let _ = f0((if false { 4u8 } else { 5u8 }));
    show!("f0"); let _ = f0(({ let v1: i32 = 7; 0u8 }));
    show!("f1"); let _ = f1((match Some(("x", 7u8)) { Some(v2) => 8usize, None => 4usize }), 1usize);
    show!("f1"); let _ = f1(app(|_| 7usize, 2u8), ({ 3usize }));
    show!("f1"); let _ = f1((if false { if false { let _ = (0usize, 6u8); } else { show!(false); } show!(0u8); 6usize } else { 7usize }), 7usize);
    show!("f1"); let _ = f1(((8u8) as usize), f0(5u8));
    show!("f2"); let _ = f2(p(""));
    show!("f2"); let _ = f2(p("yy"));
    show!("f2"); let _ = f2(p("yy"));
    show!("f2"); let _ = f2(p(""));
    show!("f3"); let _ = f3((false || true), (8u8, 3u8));
    show!("f3"); let _ = f3(!true, app(|_| (1u8, 0u8), 7u8));
    show!("f3"); let _ = f3(!false, (7u8, 5u8));
    show!("f3"); let _ = f3(({ true }), (1u8, 5u8));
    show!("f4"); let _ = f4(({ show!(8); let _ = (1u8, 0usize); ("x", 0u8) }), (7u8, 8u8), "");
    show!("f4"); let _ = f4(("yy", 4u8), (match Some((6, 7)) { Some(v8) => (2u8, 1u8), None => (4u8, 7u8) }), "x");
    show!("f4"); let _ = f4(("", 1u8), (7u8, 8u8), "x");
    show!("f4"); let _ = f4(("x", 4u8), (0u8, 3u8), "x");
    show!("f5"); let _ = f5(({ let mut v10: u8 = 6u8; let v11: (u8, (usize, u8)) = (7u8, (6usize, 8u8)); 8u8 }), 7u8, 8u8);
    show!("f5"); let _ = f5(p(6u8), ((7u8 + 4u8) % 60), 0u8);
    show!("f5"); let _ = f5(pick(true, 4u8, 8u8), 6u8, 6u8);
    show!("f5"); let _ = f5(((8u8 + 5u8) % 60), 2u8, 2u8);
}

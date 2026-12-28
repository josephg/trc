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
fn f0(a0: u8, a1: usize, a2: u8) -> u8 {
    8u8
}
fn f1(a0: &'static str, a1: usize) -> &'static str {
    let mut v2: (i32, u8) = ((((1u8 + 2u8) % 60) as i32), ((6 * 7 % 20) as u8));
    a0
}
fn f2(a0: i32) -> u8 {
    let mut v5: &'static str = (match Some(p("")) { Some(v4) => v4, None => p("yy") });
    5u8
}
fn f3(a0: u8, a1: i32) -> u8 {
    a0
}
fn f4(a0: u8, a1: (u8, u8), a2: (&'static str, u8)) -> bool {
    if let Some(v11) = Some(((1usize) == (3usize))) { let mut v12: u8 = 2u8;
    let mut v13: u8 = 2u8; }
    true
}
fn f5(a0: &'static str, a1: &'static str) -> (u8, bool) {
    (match None::<usize> { Some(v16) => (3u8, false), None => (4u8, true) })
}
fn main() {
    show!("f0"); let _ = f0(app(|_| 8u8, 6u8), ((8u8) as usize), 2u8);
    show!("f0"); let _ = f0(risk(2u8), ((8usize + 3usize) % 60), 7u8);
    show!("f0"); let _ = f0((match Some(false) { Some(v1) => 4u8, None => 5u8 }), 2usize, 2u8);
    show!("f0"); let _ = f0(p(4u8), p(5usize), 5u8);
    show!("f1"); let _ = f1(once(|| ""), ((6u8) as usize));
    show!("f1"); let _ = f1(p("yy"), (match None::<(i32, u8)> { Some(v3) => 6usize, None => 4usize }));
    show!("f1"); let _ = f1(p(""), 8usize);
    show!("f1"); let _ = f1(pick(true, "x", "x"), 7usize);
    show!("f2"); let _ = f2((if true { 4 } else { for v6 in 0..2u8 { show!(v6);
if false { continue }     show!(4); } 5 }));
    show!("f2"); let _ = f2((if true { 0 } else { let _ = (3usize, ""); 7 }));
    show!("f2"); let _ = f2((match None::<u8> { Some(v7) => 6, None => 6 }));
    show!("f2"); let _ = f2(((7usize) as i32));
    show!("f3"); let _ = f3(p(2u8), 0);
    show!("f3"); let _ = f3(once(|| 7u8), (if false { 2 } else { 6 }));
    show!("f3"); let _ = f3(((2u8) * 4u8 % 20), (match None::<(i32, i32)> { Some(v8) => 2, None => 0 }));
    show!("f3"); let _ = f3(({ 4u8 }), (if true { let _ = Some(5usize); 3 } else { let v10 = |v9: u8| { "x" }; let _ = v10(5u8); let _ = v10(8); show!(""); 2 }));
    show!("f4"); let _ = f4(({ let v14: ((bool, i32), u8) = ((false, 5), 3u8); let mut v15: u8 = 8u8; 5u8 }), (0u8, 6u8), ("yy", 2u8));
    show!("f4"); let _ = f4(app(|_| 4u8, 0u8), (8u8, 0u8), ("yy", 7u8));
    show!("f4"); let _ = f4(((0u8 + 4u8) % 60), (4u8, 6u8), ("", 5u8));
    show!("f4"); let _ = f4(app(|_| 5u8, 6u8), (4u8, 5u8), ("", 6u8));
    show!("f5"); let _ = f5(p("yy"), p(""));
    show!("f5"); let _ = f5((match Some(5) { Some(v17) => "x", None => "" }), "x");
    show!("f5"); let _ = f5(once(|| ""), ({ "" }));
    show!("f5"); let _ = f5(p("yy"), p(""));
}

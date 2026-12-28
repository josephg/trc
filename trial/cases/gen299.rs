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
fn f0() -> u8 {
    ({ 1u8 })
}
fn f1(a0: bool, a1: i32) -> Option<u8> {
    Some((if false { let mut v1: usize = 4usize; let mut v2: u8 = 5u8; v2 } else { let v3: i32 = 5; 5u8 }))
}
fn f2(a0: u8, a1: u8, a2: u8) -> Option<bool> {
    show!((if ({ (match Some(false) { Some(v5) => true, None => false }) }) { if let Some(v6) = Some(false) { if true {  } else { let v8 = |v7: u8| { let _ = (0, 1u8); let v10 = |v9: u8| { let mut v11: u8 = a1; "yy" }; let _ = v10(8u8); let _ = v10(2); v6 }; let _ = v8(1u8); let _ = v8(0); }
    let mut v12: (u8, Option<bool>) = (4u8, None::<bool>); } "" } else { let mut v13: usize = 2usize; show!(a0); "x" }));
    Some(true)
}
fn f3(a0: (usize, bool)) -> u8 {
    4u8
}
fn f4(a0: u8) -> (usize, &'static str) {
    (("x").len(), "x")
}
fn f5(a0: bool, a1: i32, a2: (&'static str, &'static str)) -> usize {
    7usize
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(({ let _ = (2, 1u8); show!(false); false }), 7);
    show!("f1"); let _ = f1((match None::<i32> { Some(v4) => false, None => true }), 0);
    show!("f1"); let _ = f1(((8u8) == (4u8)), 8);
    show!("f1"); let _ = f1(((8usize) < (8usize)), 6);
    show!("f2"); let _ = f2(({ 3u8 }), app(|_| 8u8, 7u8), 5u8);
    show!("f2"); let _ = f2((match Some(4usize) { Some(v14) => 6u8, None => 0u8 }), 2u8, 5u8);
    show!("f2"); let _ = f2(risk(3u8), (3 as u8), 7u8);
    show!("f2"); let _ = f2((if false { 1u8 } else { 7u8 }), 0u8, 3u8);
    show!("f3"); let _ = f3((1usize, false));
    show!("f3"); let _ = f3((5usize, true));
    show!("f3"); let _ = f3((4usize, true));
    show!("f3"); let _ = f3(once(|| (2usize, true)));
    show!("f4"); let _ = f4(((5usize) as u8));
    show!("f4"); let _ = f4(p(3u8));
    show!("f4"); let _ = f4(5u8);
    show!("f4"); let _ = f4(8u8);
    show!("f5"); let _ = f5((if true { true } else { if false { let v16 = |v15: u8| { if true { show!(v15);
    let mut v17: u8 = v15; } if true { let mut v18: bool = false;
    show!(v18); } else {  } (2u8, 6) }; let _ = v16(2u8); let _ = v16(2);
    show!(true); } false }), 6, ("x", "yy"));
    show!("f5"); let _ = f5(((0u8) == (6u8)), 1, ("yy", ""));
    show!("f5"); let _ = f5(({ false }), p(2), ("yy", "x"));
    show!("f5"); let _ = f5(pick(false, true, false), 4, ("yy", "x"));
}

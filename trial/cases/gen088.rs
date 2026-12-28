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
fn f0(a0: &'static str) -> u8 {
    if pick((true || true), !true, ((1usize) == (0usize))) { let v1: (u8, u8) = (2u8, 5u8); } else { let _ = None::<usize>; }
    4u8
}
fn f1(a0: (i32, P), a1: E, a2: usize) -> E {
    let mut v9: P = (if pick(({ let v4: E = (match Some(({ 3u8 })) { Some(v3) => a1, None => ({ E::A(D(0)) }) }); false }), false, true) { let v5: usize = 1usize; let mut v6: usize = v5; P { a: D(1), b: 1, c: D(11) } } else { let v7: D = D(7); let mut v8: Vec<&'static str> = Vec::<&'static str>::new(); P { a: D(0), b: 0, c: D(10) } });
    E::C
}
fn f2() -> i32 {
    3
}
fn f3(a0: u8) -> D {
    (P { c: D(6), b: 0u8, a: D(4) }).a
}
fn f4() -> bool {
    (((2usize) as i32) == ((5 + 2) % 60))
}
fn f5(a0: &'static str, a1: i32, a2: u8) -> E {
    let _ = D(a2);
    let mut v15: Option<D> = pick((a1 < (match E::A(D(3)) { E::A(v10) => a1, E::B(v11, v12) if v12 => 1, _ => 4 })), pick(app(|_| false, 0u8), Some(D(1)), once(|| None::<D>)), Some((if true { let mut v13: u8 = 2u8; D(1) } else { let v14: &'static str = ""; D(0) })));
    E::B(1, false)
}
fn main() {
    show!("f0"); let _ = f0(p(""));
    show!("f0"); let _ = f0(once(|| ""));
    show!("f0"); let _ = f0((match Some(true) { Some(v2) => "x", None => "" }));
    show!("f0"); let _ = f0(p("yy"));
    show!("f1"); let _ = f1((1, P { a: D(3), b: 3, c: D(13) }), E::C, 5usize);
    show!("f1"); let _ = f1((0, P { a: D(1), b: 1, c: D(11) }), E::C, 7usize);
    show!("f1"); let _ = f1((4, P { a: D(8), b: 8, c: D(18) }), E::C, 7usize);
    show!("f1"); let _ = f1((0, P { a: D(8), b: 8, c: D(18) }), E::B(1, false), 7usize);
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(({ 6u8 }));
    show!("f3"); let _ = f3(((2u8 + 0u8) % 60));
    show!("f3"); let _ = f3(risk(5u8));
    show!("f3"); let _ = f3(((3u8 + 5u8) % 60));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(p("yy"), pick(false, 6, 8), 7u8);
    show!("f5"); let _ = f5((if true { let _ = P { a: D(5), b: 5, c: D(15) }; for v16 in 0..3u8 { show!(4usize);
    let mut v17: usize = 1usize; } "yy" } else { show!(0u8); let mut v18: i32 = 6; "yy" }), 8, 6u8);
    show!("f5"); let _ = f5((if false { "" } else { "x" }), 5, 1u8);
    show!("f5"); let _ = f5("x", 8, 6u8);
}

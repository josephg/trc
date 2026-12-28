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
    (match Some("x") { Some(v1) => a0, None => a0 })
}
fn f1(a0: u8, a1: D, a2: D) -> P {
    (match E::B(4u8, true) { E::A(v2) => P { a: D(1), b: 1, c: D(11) }, E::B(v3, v4) if v4 => P { a: D(2), b: 2, c: D(12) }, _ => P { a: D(6), b: 6, c: D(16) } })
}
fn f2(a0: P, a1: i32) -> u8 {
    pick((8 < a1), 4u8, 1u8)
}
fn f3(a0: &'static str, a1: usize) -> (bool, P) {
    if ({ let mut v9: P = P { a: D(2), b: 2, c: D(12) }; true }) { if false { return (false, P { a: D(3), b: 3, c: D(13) }); }
    let mut v10: D = D(7); }
    (true, P { a: D(8), b: 8, c: D(18) })
}
fn f4() -> D {
    let _ = once(|| (if once(|| false) { D(1) } else { let _ = Some("x"); D(2) }));
    D(2)
}
fn f5(a0: Vec<i32>, a1: u8) -> u8 {
    a1
}
fn main() {
    show!("f0"); let _ = f0(((8u8) * 2u8 % 20));
    show!("f0"); let _ = f0(1u8);
    show!("f0"); let _ = f0((P { a: D(8), b: 8, c: D(18) }).b);
    show!("f0"); let _ = f0(pick(false, 4u8, 5u8));
    show!("f1"); let _ = f1(({ let _ = E::C; 1u8 }), D(3), D(2));
    show!("f1"); let _ = f1((P { a: D(4), b: 4, c: D(14) }).b, mk(4u8), D(8));
    show!("f1"); let _ = f1(4u8, (match E::C { E::A(v5) => D(6), E::B(v6, v7) if v7 => D(7), _ => D(6) }), D(8));
    show!("f1"); let _ = f1(once(|| 3u8), D(3u8), D(5));
    show!("f2"); let _ = f2((if false { let v8: E = E::C; P { a: D(0), b: 0, c: D(10) } } else { P { a: D(5), b: 5, c: D(15) } }), 2);
    show!("f2"); let _ = f2(pick(true, P { a: D(2), b: 2, c: D(12) }, P { a: D(6), b: 6, c: D(16) }), 7);
    show!("f2"); let _ = f2(P { a: D(3), b: 3, c: D(13) }, 0);
    show!("f2"); let _ = f2(P { c: D(1), b: 6u8, a: D(1) }, 7);
    show!("f3"); let _ = f3((match Some(("x", D(0))) { Some(v11) => "yy", None => "" }), 0usize);
    show!("f3"); let _ = f3(app(|_| "yy", 5u8), ({ 2usize }));
    show!("f3"); let _ = f3(p("x"), 3usize);
    show!("f3"); let _ = f3(p("yy"), ((1u8) as usize));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(({ let mut v12: Vec<i32> = Vec::new(); v12.push(2); v12 }), ({ let mut v13: bool = false; 8u8 }));
    show!("f5"); let _ = f5(Vec::<i32>::new(), (match E::A(D(3)) { E::A(v14) => 6u8, E::B(v15, v16) if v16 => 7u8, _ => 3u8 }));
    show!("f5"); let _ = f5(Vec::<i32>::new(), pick(true, 7u8, 1u8));
    show!("f5"); let _ = f5(Vec::<i32>::new(), (P { a: D(5), b: 5, c: D(15) }).b);
}

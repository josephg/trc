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
fn f0(a0: &'static str, a1: D) -> D {
    a1
}
fn f1(a0: bool, a1: usize, a2: (bool, &'static str)) -> bool {
    !(match E::B(7, true) { E::A(v3) => a0, E::B(v4, v5) if v5 => false, _ => false })
}
fn f2(a0: D) -> Vec<D> {
    once(|| ({ let mut v6: Vec<D> = Vec::new(); v6.push(D(8)); v6 }))
}
fn f3() -> D {
    (if false { let mut v7: &'static str = "x"; if true { return D(3); } P { a: D(4), b: 4, c: D(14) } } else { let mut v8: bool = true; P { a: D(7), b: 7, c: D(17) } }).a
}
fn f4() -> (D, P) {
    (match (match Some(Vec::<u8>::new()) { Some(v9) => E::C, None => E::B(7, true) }) { E::A(v10) => (D(6), P { a: D(6), b: 6, c: D(16) }), E::B(v11, v12) if v12 => (D(0), P { a: D(3), b: 3, c: D(13) }), _ => (D(8), P { a: D(4), b: 4, c: D(14) }) })
}
fn f5(a0: &'static str) -> E {
    let _ = (Some((if true { let v15 = |v14: u8| { for v16 in 0..2u8 { let v17: D = (once(|| P { a: D(8), b: 8, c: D(18) })).a;
    if false { let mut v18: i32 = 6;
    let v19: u8 = 6u8; } else { show!(v16); } } let _ = Some(true); E::C }; let _ = v15(7u8); let _ = v15(2); for v20 in 0..3u8 { if true { continue }     show!(7); } 4u8 } else { let mut v21: D = D(0); 1u8 }))).map(|v13| a0);
    E::B(7, true)
}
fn main() {
    show!("f0"); let _ = f0((match Some("x") { Some(v1) => v1, None => "" }), D(7));
    show!("f0"); let _ = f0(p("x"), (P { a: D(4), b: 4, c: D(14) }).c);
    show!("f0"); let _ = f0((match Some(("x", 3u8)) { Some(v2) => "x", None => "x" }), D(7));
    show!("f0"); let _ = f0(p("x"), mk(1u8));
    show!("f1"); let _ = f1((true && false), 7usize, (true, ""));
    show!("f1"); let _ = f1(false, ((8u8) as usize), (true, "yy"));
    show!("f1"); let _ = f1(true, pick(true, 1usize, 6usize), (true, ""));
    show!("f1"); let _ = f1(false, ((6u8) as usize), (true, ""));
    show!("f2"); let _ = f2(f0("x", D(5)));
    show!("f2"); let _ = f2(D(6u8));
    show!("f2"); let _ = f2(once(|| D(1)));
    show!("f2"); let _ = f2(once(|| D(1)));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((match None::<(P, i32)> { Some(v22) => "yy", None => "" }));
    show!("f5"); let _ = f5(p("x"));
    show!("f5"); let _ = f5(pick(true, "x", "yy"));
    show!("f5"); let _ = f5(({ show!(0u8); show!(1u8); "yy" }));
}

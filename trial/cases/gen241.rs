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
fn f0(a0: Option<&'static str>, a1: bool, a2: (u8, D)) -> bool {
    if ({ true }) { return a1; }
    (if a1 { for v1 in 0..3u8 { let v2: u8 = 4u8; } let mut v3: (Option<E>, Vec<E>) = (Some(E::B(4, false)), Vec::<E>::new()); false } else { true })
}
fn f1(a0: &'static str, a1: D) -> bool {
    ({ let v5: D = a1; false })
}
fn f2(a0: (P, u8)) -> E {
    show!((((if false { if let Some(v9) = pick((false || true), None::<Vec<D>>, Some(Vec::<D>::new())) { let v10: D = D(5);
    let v11: (&'static str, i32) = ("x", 1); } "yy" } else { "" }).len()) * 2usize % 20));
    E::A(D(3))
}
fn f3(a0: P) -> P {
    a0
}
fn f4() -> Vec<D> {
    ({ let mut v21: Vec<D> = Vec::new(); v21.push(pick(false, D(3), D(7))); v21 })
}
fn f5(a0: &'static str) -> bool {
    if let Some(v25) = Some((if true { let _ = pick(pick(false, ((7u8) < (0u8)), !true), once(|| ({ let v24: (Vec<D>, D) = (match ({ let v22: (u8, E) = (7u8, E::A(D(3))); None::<&'static str> }) { Some(v23) => (Vec::<D>::new(), D(5)), None => (Vec::<D>::new(), D(5)) }); Vec::<u8>::new() })), Vec::<u8>::new()); 2u8 } else { 6u8 })) { let v26: Option<u8> = None::<u8>;
    show!(0); }
    true
}
fn main() {
    show!("f0"); let _ = f0((match None::<E> { Some(v4) => Some(""), None => Some("yy") }), false, (4u8, D(3)));
    show!("f0"); let _ = f0(({ None::<&'static str> }), app(|_| true, 8u8), (3u8, D(4)));
    show!("f0"); let _ = f0(pick(false, Some("yy"), Some("yy")), true, (6u8, D(6)));
    show!("f0"); let _ = f0(Some("yy"), ((5u8) == (0u8)), (4u8, D(8)));
    show!("f1"); let _ = f1(p("yy"), D(2u8));
    show!("f1"); let _ = f1(p("yy"), app(|_| D(7), 2u8));
    show!("f1"); let _ = f1(pick(true, "yy", "x"), D(5));
    show!("f1"); let _ = f1((match E::B(4, false) { E::A(v6) => "x", E::B(v7, v8) if v8 => "x", _ => "" }), D(1));
    show!("f2"); let _ = f2((match E::A(D(0)) { E::A(v12) => (P { a: D(1), b: 1, c: D(11) }, 7u8), E::B(v13, v14) if v14 => (P { a: D(3), b: 3, c: D(13) }, 8u8), _ => (P { a: D(6), b: 6, c: D(16) }, 4u8) }));
    show!("f2"); let _ = f2((P { a: D(7), b: 7, c: D(17) }, 7u8));
    show!("f2"); let _ = f2((if false { show!(8u8); (P { a: D(8), b: 8, c: D(18) }, 4u8) } else { (P { a: D(0), b: 0, c: D(10) }, 2u8) }));
    show!("f2"); let _ = f2((match E::C { E::A(v15) => (P { a: D(4), b: 4, c: D(14) }, 1u8), E::B(v16, v17) if v17 => (P { a: D(1), b: 1, c: D(11) }, 8u8), _ => (P { a: D(7), b: 7, c: D(17) }, 1u8) }));
    show!("f3"); let _ = f3(P { c: D(3), b: 3u8, a: D(3) });
    show!("f3"); let _ = f3((if false { P { a: D(8), b: 8, c: D(18) } } else { let _ = Vec::<bool>::new(); P { a: D(3), b: 3, c: D(13) } }));
    show!("f3"); let _ = f3(pick(false, P { a: D(8), b: 8, c: D(18) }, P { a: D(4), b: 4, c: D(14) }));
    show!("f3"); let _ = f3((match E::A(D(6)) { E::A(v18) => P { a: D(0), b: 0, c: D(10) }, E::B(v19, v20) if v20 => P { a: D(0), b: 0, c: D(10) }, _ => P { a: D(8), b: 8, c: D(18) } }));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(({ "x" }));
    show!("f5"); let _ = f5((match E::C { E::A(v27) => "", E::B(v28, v29) if v29 => "x", _ => "" }));
    show!("f5"); let _ = f5(({ show!(7usize); let mut v30: &'static str = "x"; "yy" }));
    show!("f5"); let _ = f5(p("yy"));
}

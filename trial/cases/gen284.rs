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
fn f0(a0: &'static str, a1: Vec<D>) -> Vec<E> {
    app(|_| Vec::<E>::new(), 0u8)
}
fn f1(a0: u8, a1: (bool, u8), a2: P) -> (u8, P) {
    app(|_| (3u8, P { a: D(4), b: 4, c: D(14) }), 8u8)
}
fn f2(a0: Vec<bool>, a1: bool, a2: u8) -> (bool, &'static str) {
    let _ = ({ mk(a2) });
    let mut v8: usize = (match (match (match E::B(1, false) { E::A(v3) => Some(P { a: D(6), b: 6, c: D(16) }), E::B(v4, v5) if v5 => Some(P { a: D(2), b: 2, c: D(12) }), _ => Some(P { a: D(0), b: 0, c: D(10) }) }) { Some(v6) => Some(3), None => None::<i32> }) { Some(v7) => 2usize, None => 6usize });
    (true, "x")
}
fn f3(a0: &'static str, a1: P, a2: &'static str) -> D {
    let mut v12: i32 = pick(((if false { let v9: D = mk((if once(|| true) { p(1u8) } else { 1u8 })); 3 } else { let v10: &'static str = a0; if let Some(v11) = None::<E> { show!(2u8);
    if false { return D(5); } } 0 }) < 6), 0, 0);
    D(4)
}
fn f4(a0: u8, a1: D, a2: E) -> (P, bool) {
    let v15 = |v14: u8| { show!((match once(|| (match Some(None::<u8>) { Some(v16) => None::<E>, None => Some(E::B(4, false)) })) { Some(v17) => 0u8, None => 0u8 })); let mut v18: E = E::B(4, false); P { a: D(5), b: 5, c: D(15) } }; let _ = v15(6u8); let _ = v15(8);
    (P { a: D(3), b: 3, c: D(13) }, true)
}
fn f5() -> D {
    let mut v22: i32 = ((app(|_| ({ let _ = E::B(7, true); 1 }), 6u8) + 8) % 60);
    D(5)
}
fn main() {
    show!("f0"); let _ = f0(p("x"), ({ let mut v1: Vec<D> = Vec::new(); v1.push(D(0)); v1 }));
    show!("f0"); let _ = f0((match Some(P { a: D(3), b: 3, c: D(13) }) { Some(v2) => "yy", None => "yy" }), Vec::<D>::new());
    show!("f0"); let _ = f0(pick(true, "", "x"), Vec::<D>::new());
    show!("f0"); let _ = f0(p(""), pick(true, Vec::<D>::new(), Vec::<D>::new()));
    show!("f1"); let _ = f1((D(3)).get(), pick(true, (false, 4u8), (true, 1u8)), P { a: D(0), b: 0, c: D(10) });
    show!("f1"); let _ = f1(once(|| 6u8), (true, 8u8), P { a: D(3), b: 3, c: D(13) });
    show!("f1"); let _ = f1(pick(true, 3u8, 3u8), (true, 4u8), P { a: D(4), b: 4, c: D(14) });
    show!("f1"); let _ = f1(once(|| 7u8), (true, 5u8), P { a: D(5), b: 5, c: D(15) });
    show!("f2"); let _ = f2(Vec::<bool>::new(), (true || false), 0u8);
    show!("f2"); let _ = f2(Vec::<bool>::new(), pick(false, false, true), 0u8);
    show!("f2"); let _ = f2(Vec::<bool>::new(), app(|_| false, 1u8), 7u8);
    show!("f2"); let _ = f2((if true { Vec::<bool>::new() } else { let _ = D(0); Vec::<bool>::new() }), true, 2u8);
    show!("f3"); let _ = f3(p("x"), (if true { let _ = E::B(7, true); P { a: D(4), b: 4, c: D(14) } } else { let _ = (E::B(7, true), D(3)); let mut v13: (u8, D) = (0u8, D(2)); P { a: D(8), b: 8, c: D(18) } }), "yy");
    show!("f3"); let _ = f3(p("x"), P { c: D(2), b: 6u8, a: D(8) }, "x");
    show!("f3"); let _ = f3("", once(|| P { a: D(2), b: 2, c: D(12) }), "");
    show!("f3"); let _ = f3(once(|| "x"), ({ let _ = Vec::<D>::new(); P { a: D(4), b: 4, c: D(14) } }), "x");
    show!("f4"); let _ = f4((Some(D(8))).more(), D(4u8), E::C);
    show!("f4"); let _ = f4((match None::<D> { Some(v19) => 5u8, None => 4u8 }), D(7), E::A(D(6)));
    show!("f4"); let _ = f4((P { a: D(7), b: 7, c: D(17) }).b, mk(1u8), E::B(4, false));
    show!("f4"); let _ = f4(once(|| 5u8), ({ let v20: (&'static str, u8) = ("", 3u8); let mut v21: u8 = 5u8; D(0) }), E::C);
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

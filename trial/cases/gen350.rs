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
fn f0(a0: u8, a1: P) -> P {
    a1
}
fn f1(a0: u8, a1: (bool, &'static str), a2: (D, D)) -> (E, &'static str) {
    (if (8 == 4) { (E::C, "") } else { let mut v4: Vec<i32> = Vec::<i32>::new(); (E::C, "x") })
}
fn f2(a0: D) -> E {
    show!((match (match None::<u8> { Some(v6) => Some(E::A(D(0))), None => None::<E> }) { Some(v7) => (match (match Some(Some(true)) { Some(v8) => E::B(4, false), None => E::B(4, false) }) { E::A(v9) => (match v7 { E::A(v12) => true, E::B(v13, v14) if v14 => v14, _ => true }), E::B(v10, v11) if v11 => true, _ => false }), None => false }));
    E::C
}
fn f3(a0: bool, a1: D) -> &'static str {
    let v21: Option<E> = (match Some((match Some(Vec::<&'static str>::new()) { Some(v19) => P { a: D(2), b: 2, c: D(12) }, None => P { a: D(5), b: 5, c: D(15) } })) { Some(v20) => Some(E::C), None => None::<E> });
    ""
}
fn f4(a0: (&'static str, P)) -> D {
    mk(((5usize) as u8))
}
fn f5() -> (u8, D) {
    let v26: &'static str = once(|| p("yy"));
    (7u8, D(4))
}
fn main() {
    show!("f0"); let _ = f0((if false { show!(8u8); 3u8 } else { 0u8 }), P { a: D(7), b: 7, c: D(17) });
    show!("f0"); let _ = f0(((6usize) as u8), P { c: D(8), b: 7u8, a: D(8) });
    show!("f0"); let _ = f0(({ 3u8 }), P { a: D(4), b: 4, c: D(14) });
    show!("f0"); let _ = f0((match E::B(7, true) { E::A(v1) => 1u8, E::B(v2, v3) if v3 => 7u8, _ => 2u8 }), P { a: D(3), b: 3, c: D(13) });
    show!("f1"); let _ = f1(risk(8u8), app(|_| (true, ""), 3u8), (D(1), D(3)));
    show!("f1"); let _ = f1((P { a: D(5), b: 5, c: D(15) }).b, (true, "yy"), (D(1), D(5)));
    show!("f1"); let _ = f1(({ let _ = (D(8), true); let v5: Option<Vec<D>> = None::<Vec<D>>; 0u8 }), (true, "x"), (D(4), D(6)));
    show!("f1"); let _ = f1(size(D(2)), (false, ""), (D(1), D(2)));
    show!("f2"); let _ = f2((match E::C { E::A(v15) => D(7), E::B(v16, v17) if v17 => D(2), _ => D(3) }));
    show!("f2"); let _ = f2(app(|_| D(4), 4u8));
    show!("f2"); let _ = f2((match None::<&'static str> { Some(v18) => D(3), None => D(5) }));
    show!("f2"); let _ = f2(pick(false, D(0), D(0)));
    show!("f3"); let _ = f3(false, D(5));
    show!("f3"); let _ = f3(false, (match E::C { E::A(v22) => D(7), E::B(v23, v24) if v24 => D(6), _ => D(4) }));
    show!("f3"); let _ = f3((if false { let _ = D(4); true } else { show!(false); false }), D(1));
    show!("f3"); let _ = f3(false, mk(3u8));
    show!("f4"); let _ = f4(("yy", P { a: D(7), b: 7, c: D(17) }));
    show!("f4"); let _ = f4((match None::<u8> { Some(v25) => ("x", P { a: D(5), b: 5, c: D(15) }), None => ("yy", P { a: D(2), b: 2, c: D(12) }) }));
    show!("f4"); let _ = f4(("", P { a: D(6), b: 6, c: D(16) }));
    show!("f4"); let _ = f4(("", P { a: D(8), b: 8, c: D(18) }));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

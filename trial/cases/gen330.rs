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
fn f0(a0: bool, a1: (u8, u8)) -> D {
    if true { return pick(false, D(5), D(5)); }
    let mut v1: D = D(6u8);
    D(v1.set(v1.get() % 9 + 8u8))
}
fn f1(a0: P, a1: E) -> E {
    a1
}
fn f2(a0: P, a1: Option<u8>) -> Option<bool> {
    Some(true)
}
fn f3(a0: P, a1: P) -> (D, bool) {
    (D(8u8), app(|_| false, 3u8))
}
fn f4() -> Vec<E> {
    let mut v18: &'static str = p("yy");
    let v23: (Option<u8>, usize) = (match Some(p("yy")) { Some(v19) => (Some(0u8), (match E::B(4, false) { E::A(v20) => 4usize, E::B(v21, v22) if v22 => 0usize, _ => 0usize })), None => (Some(2u8), 8usize) });
    Vec::<E>::new()
}
fn f5(a0: bool, a1: (E, &'static str)) -> u8 {
    show!(a0);
    let mut v24: &'static str = p("");
    let v26 = |v25: u8| { show!(((pick(({ let v28 = |v27: u8| { let v32: (i32, E) = (match E::B(v25, a0) { E::A(v29) => (app(|_| 8, 7u8), app(|_| E::B(7, true), 8u8)), E::B(v30, v31) if v31 => (2, E::C), _ => (pick(false, 0, 8), E::B(1, false)) }); let mut v33: u8 = 5u8; (D(1), P { a: D(6), b: 6, c: D(16) }) }; let _ = v28(3u8); let _ = v28(5); let _ = Some(E::C); false }), 1usize, 0usize)) * 1usize % 20)); let v34: D = D(2); Vec::<u8>::new() }; let _ = v26(0u8); let _ = v26(5);
    8u8
}
fn main() {
    show!("f0"); let _ = f0(!true, ({ (6u8, 2u8) }));
    show!("f0"); let _ = f0(({ true }), once(|| (0u8, 0u8)));
    show!("f0"); let _ = f0(((0usize) < (8usize)), (5u8, 2u8));
    show!("f0"); let _ = f0((if false { let _ = (2u8, 0usize); true } else { let mut v2: Vec<&'static str> = Vec::<&'static str>::new(); let _ = (6u8, "yy"); true }), (3u8, 0u8));
    show!("f1"); let _ = f1(P { a: D(1), b: 1, c: D(11) }, E::B(7, true));
    show!("f1"); let _ = f1(once(|| P { a: D(3), b: 3, c: D(13) }), (match Some(D(0)) { Some(v3) => E::A(D(6)), None => E::A(D(0)) }));
    show!("f1"); let _ = f1(pick(true, P { a: D(2), b: 2, c: D(12) }, P { a: D(7), b: 7, c: D(17) }), E::C);
    show!("f1"); let _ = f1(P { c: D(8), b: 8u8, a: D(0) }, E::A(D(0)));
    show!("f2"); let _ = f2((if true { P { a: D(8), b: 8, c: D(18) } } else { show!(true); P { a: D(7), b: 7, c: D(17) } }), Some(8u8));
    show!("f2"); let _ = f2(({ P { a: D(4), b: 4, c: D(14) } }), ({ for v4 in 0..4u8 { let _ = ("", true);
    if false { show!(2);
    show!(2u8); } } if true { show!(3usize);
    let mut v5: D = D(2); } else { if true { let mut v6: &'static str = "x";
    let v7: P = P { a: D(5), b: 5, c: D(15) }; } } Some(8u8) }));
    show!("f2"); let _ = f2(pick(true, P { a: D(3), b: 3, c: D(13) }, P { a: D(1), b: 1, c: D(11) }), None::<u8>);
    show!("f2"); let _ = f2((match E::A(D(6)) { E::A(v8) => P { a: D(4), b: 4, c: D(14) }, E::B(v9, v10) if v10 => P { a: D(5), b: 5, c: D(15) }, _ => P { a: D(6), b: 6, c: D(16) } }), Some(6u8));
    show!("f3"); let _ = f3((match E::A(D(3)) { E::A(v11) => P { a: D(4), b: 4, c: D(14) }, E::B(v12, v13) if v13 => P { a: D(0), b: 0, c: D(10) }, _ => P { a: D(3), b: 3, c: D(13) } }), P { a: D(4), b: 4, c: D(14) });
    show!("f3"); let _ = f3(({ let v14: E = E::C; let _ = P { a: D(4), b: 4, c: D(14) }; P { a: D(6), b: 6, c: D(16) } }), P { a: D(2), b: 2, c: D(12) });
    show!("f3"); let _ = f3(P { c: D(3), b: 6u8, a: D(2) }, P { a: D(6), b: 6, c: D(16) });
    show!("f3"); let _ = f3((match E::B(1, false) { E::A(v15) => P { a: D(1), b: 1, c: D(11) }, E::B(v16, v17) if v17 => P { a: D(3), b: 3, c: D(13) }, _ => P { a: D(5), b: 5, c: D(15) } }), P { a: D(5), b: 5, c: D(15) });
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((1 < 8), (E::C, "yy"));
    show!("f5"); let _ = f5(({ true }), (E::C, "yy"));
    show!("f5"); let _ = f5(((1u8) < (5u8)), (E::A(D(0)), ""));
    show!("f5"); let _ = f5(app(|_| false, 5u8), ({ (E::B(1, false), "x") }));
}

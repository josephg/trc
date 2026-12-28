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
fn f0(a0: &'static str) -> Vec<usize> {
    let mut v6: Option<i32> = once(|| (match (if false { Some(2u8) } else { Some(2u8) }) { Some(v1) => (match E::A(D(6)) { E::A(v2) => Some(5), E::B(v3, v4) if v4 => None::<i32>, _ => Some(0) }), None => (match Some(2u8) { Some(v5) => Some(5), None => Some(1) }) }));
    v6 = v6;
    let v7: E = E::B((P { a: D(7), b: 7, c: D(17) }).b, false);
    if false { return ({ let mut v8: Vec<usize> = Vec::new(); v8.push(7usize); v8 }); }
    show!(a0);
    for v9 in 0..4u8 { let v10: Vec<D> = Vec::<D>::new(); }
    Vec::<usize>::new()
}
fn f1(a0: D, a1: &'static str, a2: D) -> D {
    if ((!true) && (if true { let v14: usize = 2usize; let v15: Vec<P> = Vec::<P>::new(); true } else { let v17 = |v16: u8| { let v18: Option<usize> = None::<usize>; Some("yy") }; let _ = v17(0u8); let _ = v17(8); true })) { if false { if let Some(v19) = Some(None::<bool>) { if let Some(v20) = Some(1u8) { if true { return D(4); }
    let mut v21: &'static str = a1; }
    let v22: D = a2; } } else { let v23: D = D(7); }
    if let Some(v24) = Some(false) { let mut v25: u8 = 7u8;
    if let Some(v26) = Some(E::C) { let _ = (D(2), 4);
    let v27: Vec<u8> = Vec::<u8>::new(); } } }
    D(5)
}
fn f2(a0: (i32, u8)) -> E {
    if (if true { let _ = pick((if (match E::B(1, false) { E::A(v37) => false, E::B(v38, v39) if v39 => true, _ => true }) { true } else { let v40: D = D(8); true }), Some(4), None::<i32>); false } else { false }) { return E::C; }
    E::A(D(3))
}
fn f3(a0: D, a1: Vec<u8>) -> u8 {
    let mut v45: P = P { c: a0, b: ((pick(true, 3u8, 7u8) + ((2u8) * 8u8 % 20)) % 60), a: (match E::B(4, false) { E::A(v42) => D(0), E::B(v43, v44) if v44 => D(7), _ => D(5) }) };
    0u8
}
fn f4() -> E {
    if ({ true }) { return E::B(1, false); }
    E::C
}
fn f5(a0: Option<D>, a1: D, a2: (usize, P)) -> bool {
    let v49: D = mk(2u8);
    (match Some(false) { Some(v50) => v50, None => false })
}
fn main() {
    show!("f0"); let _ = f0(pick(true, "yy", "x"));
    show!("f0"); let _ = f0(p(""));
    show!("f0"); let _ = f0(p("x"));
    show!("f0"); let _ = f0((match E::C { E::A(v11) => "", E::B(v12, v13) if v13 => "x", _ => "" }));
    show!("f1"); let _ = f1(mk(7u8), ({ for v28 in 0..4u8 { show!(8usize);
    for v29 in 0..2u8 { let v31 = |v30: u8| { let mut v32: Option<D> = None::<D>; let v33: E = E::C; 8usize }; let _ = v31(5u8); let _ = v31(4); } } "" }), D(2));
    show!("f1"); let _ = f1(pick(false, D(8), D(0)), "yy", D(3));
    show!("f1"); let _ = f1(mk(4u8), (match E::A(D(3)) { E::A(v34) => "x", E::B(v35, v36) if v36 => "x", _ => "x" }), D(7));
    show!("f1"); let _ = f1(D(5u8), p("yy"), D(2));
    show!("f2"); let _ = f2((match None::<u8> { Some(v41) => (6, 8u8), None => (2, 2u8) }));
    show!("f2"); let _ = f2(pick(true, (6, 2u8), (5, 3u8)));
    show!("f2"); let _ = f2((4, 2u8));
    show!("f2"); let _ = f2((5, 1u8));
    show!("f3"); let _ = f3((P { a: D(4), b: 4, c: D(14) }).a, ({ let mut v46: Vec<u8> = Vec::new(); v46.push(6u8); v46 }));
    show!("f3"); let _ = f3(mk(2u8), (if false { Vec::<u8>::new() } else { Vec::<u8>::new() }));
    show!("f3"); let _ = f3(f1(D(8), "", D(8)), Vec::<u8>::new());
    show!("f3"); let _ = f3(once(|| D(3)), (if true { let v47: Option<E> = None::<E>; Vec::<u8>::new() } else { let mut v48: &'static str = "yy"; Vec::<u8>::new() }));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((match Some(("x", false)) { Some(v51) => None::<D>, None => Some(D(6)) }), D(6), (6usize, P { a: D(8), b: 8, c: D(18) }));
    show!("f5"); let _ = f5(Some(D(8)), mk(4u8), (5usize, P { a: D(1), b: 1, c: D(11) }));
    show!("f5"); let _ = f5(Some(D(0)), app(|_| D(2), 8u8), (7usize, P { a: D(4), b: 4, c: D(14) }));
    show!("f5"); let _ = f5(Some(D(6)), (match E::B(4, false) { E::A(v52) => D(4), E::B(v53, v54) if v54 => D(8), _ => D(8) }), (7usize, P { a: D(5), b: 5, c: D(15) }));
}

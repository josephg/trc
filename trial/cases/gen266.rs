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
fn f0(a0: P, a1: i32) -> u8 {
    let v1: u8 = risk(risk(pick(false, 4u8, 1u8)));
    let _ = (P { c: app(|_| D(0), 2u8), b: 5u8, a: D(5) }, 7u8);
    v1
}
fn f1() -> u8 {
    let v4 = |v3: u8| { let v8: (P, E) = (once(|| (if false { let v6 = |v5: u8| { (v5 as i32) }; let _ = v6(2u8); let _ = v6(0); let mut v7: D = D(2); P { a: D(7), b: 7, c: D(17) } } else { P { a: D(5), b: 5, c: D(15) } })), E::A(D(0))); let v9: P = P { a: D(8), b: 8, c: D(18) }; (6u8, false) }; let _ = v4(6u8); let _ = v4(0);
    5u8
}
fn f2(a0: usize, a1: D, a2: Option<usize>) -> i32 {
    let v13: Option<u8> = (match E::A(D(0)) { E::A(v10) => Some(1u8), E::B(v11, v12) if v12 => Some(3u8), _ => None::<u8> });
    0
}
fn f3(a0: E) -> i32 {
    let v20: usize = (({ for v16 in 0..4u8 { if pick(true, true, true) { continue }     if pick(!true, (if false { show!(v16); false } else { false }), (match E::A(D(6)) { E::A(v17) => false, E::B(v18, v19) if v19 => v19, _ => true })) { show!(3); } } p(1usize) }) * 0usize % 20);
    let _ = mk((match Some(Some(D(4))) { Some(v21) => (if true { if once(|| ({ true })) { let v23 = |v22: u8| { show!((v20 < (if (if true { let v27: P = (if false { let mut v24: &'static str = p("yy"); let _ = E::A(mk(v22)); P { c: D(3), b: 8u8, a: D(7) } } else { let v25: u8 = v22; let v26: bool = false; P { a: D(0), b: 0, c: D(10) } }); false } else { false }) { 6usize } else { let v28: P = P { a: D(7), b: 7, c: D(17) }; if true { for v29 in 0..4u8 { let mut v30: Vec<E> = Vec::<E>::new();
    let _ = E::C; }
    let mut v31: usize = v20; } v20 }))); let _ = D(7); P { a: D(7), b: 7, c: D(17) } }; let _ = v23(2u8); let _ = v23(3);
    let mut v32: E = a0; } else { if let Some(v33) = Some(Vec::<D>::new()) { let _ = (7, D(2)); } } 8u8 } else { 1u8 }), None => 7u8 }));
    1
}
fn f4(a0: Option<bool>) -> i32 {
    (match pick(false, E::B(7, true), E::A(D(0))) { E::A(v34) => 4, E::B(v35, v36) if v36 => 0, _ => 2 })
}
fn f5(a0: u8, a1: D) -> u8 {
    f1()
}
fn main() {
    show!("f0"); let _ = f0(P { c: D(2), b: 2u8, a: D(0) }, 2);
    show!("f0"); let _ = f0((match Some(E::C) { Some(v2) => P { a: D(0), b: 0, c: D(10) }, None => P { a: D(3), b: 3, c: D(13) } }), 8);
    show!("f0"); let _ = f0(P { c: D(2), b: 1u8, a: D(5) }, 4);
    show!("f0"); let _ = f0(P { c: D(6), b: 5u8, a: D(0) }, 8);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(pick(false, 1usize, 5usize), D(2), Some(4usize));
    show!("f2"); let _ = f2(0usize, (match Some(D(6)) { Some(v14) => D(1), None => D(7) }), Some(4usize));
    show!("f2"); let _ = f2(p(1usize), (P { a: D(1), b: 1, c: D(11) }).a, Some(0usize));
    show!("f2"); let _ = f2((match Some(Vec::<P>::new()) { Some(v15) => 1usize, None => 6usize }), D(6), Some(7usize));
    show!("f3"); let _ = f3((if false { E::B(4, false) } else { E::C }));
    show!("f3"); let _ = f3(E::B(4u8, true));
    show!("f3"); let _ = f3(pick(true, E::C, E::A(D(3))));
    show!("f3"); let _ = f3(E::B(7, true));
    show!("f4"); let _ = f4((if true { let _ = Vec::<&'static str>::new(); let v38 = |v37: u8| { let v39: bool = true; let _ = (E::B(1, false), E::A(D(3))); (E::A(D(6)), P { a: D(1), b: 1, c: D(11) }) }; let _ = v38(6u8); let _ = v38(2); None::<bool> } else { None::<bool> }));
    show!("f4"); let _ = f4(app(|_| Some(true), 2u8));
    show!("f4"); let _ = f4(Some(false));
    show!("f4"); let _ = f4(None::<bool>);
    show!("f5"); let _ = f5(((8u8) * 4u8 % 20), (match Some(5) { Some(v40) => D(6), None => D(7) }));
    show!("f5"); let _ = f5(app(|_| 0u8, 5u8), D(1u8));
    show!("f5"); let _ = f5((P { a: D(0), b: 0, c: D(10) }).b, pick(false, D(7), D(8)));
    show!("f5"); let _ = f5(pick(true, 0u8, 0u8), D(8));
}

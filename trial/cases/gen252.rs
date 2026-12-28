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
fn f0(a0: P, a1: bool, a2: usize) -> usize {
    if let Some(v1) = Some(({ a0 })) { let _ = P { a: D(4), b: 4, c: D(14) }; }
    a2
}
fn f1() -> Vec<E> {
    (match app(|_| E::A(D(6)), 4u8) { E::A(v5) => Vec::<E>::new(), E::B(v6, v7) if v7 => Vec::<E>::new(), _ => Vec::<E>::new() })
}
fn f2(a0: E) -> u8 {
    show!(p((match (match E::A(D(3)) { E::A(v8) => Some(7u8), E::B(v9, v10) if v10 => Some(3u8), _ => None::<u8> }) { Some(v11) => v11, None => 7u8 })));
    let v13 = |v12: u8| { mk((match E::A(D(6)) { E::A(v14) => v12, E::B(v15, v16) if v16 => v12, _ => v12 })) }; let _ = v13(5u8); let _ = v13(7);
    2u8
}
fn f3(a0: bool, a1: P, a2: &'static str) -> &'static str {
    let mut v42: i32 = ((match (if false { if ({ let mut v22: Vec<P> = pick(a0, ({ let mut v20: Vec<P> = Vec::new(); v20.push(a1); v20 }), ({ let mut v21: Vec<P> = Vec::new(); v21.push(P { c: D(7), b: 0u8, a: D(2) }); v21 })); !a0 }) { let v23: bool = a0;
    for v24 in 0..2u8 { show!(v24);
if ((7usize) < (2usize)) { continue }     for v25 in 0..4u8 { let _ = ({ let mut v26: Vec<&'static str> = Vec::new(); v26.push(a2); v26 });
    for v27 in 0..4u8 { show!((match (if v23 { let v29 = |v28: u8| { (if false { D(0) } else { let mut v32: bool = (if (2 < (1 * 3 % 20)) { once(|| a0) } else { let _ = (if (7 == 6) { let _ = pick((match ({ None::<&'static str> }) { Some(v30) => (match Some((D(6), P { a: D(0), b: 0, c: D(10) })) { Some(v31) => true, None => false }), None => true }), (P { a: D(6), b: 6, c: D(16) }, "yy"), (P { a: D(4), b: 4, c: D(14) }, "x")); (E::A(D(3)), 0usize) } else { (E::C, 4usize) }); false }); D(1) }) }; let _ = v29(6u8); let _ = v29(0); if let Some(v33) = Some((E::A(D(6)), D(6))) {  } Some(Vec::<usize>::new()) } else { let v35 = |v34: u8| { show!(v27); let _ = D(3); Vec::<E>::new() }; let _ = v35(1u8); let _ = v35(4); None::<Vec<usize>> }) { Some(v36) => "", None => a2 }));
if a0 { break }     let mut v37: Option<&'static str> = None::<&'static str>; } } } } else { let mut v38: u8 = 2u8; } show!(a2); E::C } else { E::C }) { E::A(v39) => 0, E::B(v40, v41) if v41 => 7, _ => 0 }) * 8 % 20);
    "yy"
}
fn f4(a0: E) -> usize {
    (match Some(0u8) { Some(v43) => 0usize, None => 7usize })
}
fn f5() -> Option<D> {
    let _ = (if ({ !true }) { let v44: Option<D> = None::<D>; let v46 = |v45: u8| { true }; let _ = v46(1u8); let _ = v46(7); Vec::<&'static str>::new() } else { Vec::<&'static str>::new() });
    Some(D(4))
}
fn main() {
    show!("f0"); let _ = f0(P { c: D(3), b: 3u8, a: D(0) }, true, 3usize);
    show!("f0"); let _ = f0(P { c: D(3), b: 2u8, a: D(0) }, true, 0usize);
    show!("f0"); let _ = f0(P { c: D(5), b: 8u8, a: D(8) }, true, 4usize);
    show!("f0"); let _ = f0((match E::B(1, false) { E::A(v2) => P { a: D(2), b: 2, c: D(12) }, E::B(v3, v4) if v4 => P { a: D(4), b: 4, c: D(14) }, _ => P { a: D(2), b: 2, c: D(12) } }), true, 0usize);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((if false { if true { let mut v17: usize = 7usize;
    let _ = None::<u8>; } let v18: u8 = 4u8; E::A(D(6)) } else { let _ = P { a: D(8), b: 8, c: D(18) }; show!(4u8); E::A(D(3)) }));
    show!("f2"); let _ = f2(E::C);
    show!("f2"); let _ = f2(({ show!(5u8); E::C }));
    show!("f2"); let _ = f2((match Some(E::B(4, false)) { Some(v19) => E::B(1, false), None => E::B(1, false) }));
    show!("f3"); let _ = f3(!false, once(|| P { a: D(0), b: 0, c: D(10) }), "x");
    show!("f3"); let _ = f3(pick(true, false, false), P { a: D(2), b: 2, c: D(12) }, "yy");
    show!("f3"); let _ = f3(app(|_| true, 3u8), P { a: D(1), b: 1, c: D(11) }, "x");
    show!("f3"); let _ = f3(pick(true, true, true), P { a: D(8), b: 8, c: D(18) }, "x");
    show!("f4"); let _ = f4(E::A(D(0)));
    show!("f4"); let _ = f4(({ E::B(4, false) }));
    show!("f4"); let _ = f4(E::B(7u8, false));
    show!("f4"); let _ = f4(E::B(5u8, true));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

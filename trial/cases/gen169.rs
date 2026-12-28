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
fn f0(a0: bool, a1: D) -> u8 {
    show!(((p(1usize) + pick(!a0, ({ 4usize }), ({ let mut v4: i32 = (match E::B(7, true) { E::A(v1) => 1, E::B(v2, v3) if v3 => 3, _ => 0 }); let v5: Vec<(i32, D)> = Vec::<(i32, D)>::new(); 5usize }))) % 60));
    0u8
}
fn f1(a0: Option<E>) -> Vec<u8> {
    ({ let mut v6: Vec<u8> = Vec::new(); v6.push((P { a: D(4), b: 4, c: D(14) }).b); v6 })
}
fn f2(a0: Option<&'static str>, a1: (i32, u8)) -> Option<usize> {
    (match E::A(D(3)) { E::A(v7) => None::<usize>, E::B(v8, v9) if v9 => Some(1usize), _ => None::<usize> })
}
fn f3(a0: (D, D), a1: bool, a2: u8) -> D {
    if ((8u8) < a2) { let v14: (u8, (i32, P)) = ({ if (2 == 2) { return pick(true, D(4), D(8)); } let mut v13: Vec<u8> = app(|_| Vec::<u8>::new(), 5u8); (4u8, (7, P { a: D(8), b: 8, c: D(18) })) });
    let mut v15: (u8, bool) = (6u8, false); }
    D(8)
}
fn f4(a0: usize, a1: E, a2: u8) -> D {
    let mut v33: D = (match ({ let mut v29: Option<bool> = ({ for v20 in 0..4u8 { for v21 in 0..3u8 { let mut v26: Vec<u8> = once(|| ({ ({ for v22 in 0..3u8 {  } for v23 in 0..3u8 { for v24 in 0..2u8 { if true { continue }     let mut v25: Vec<E> = Vec::<E>::new(); }
if true { continue } } Vec::<u8>::new() }) }));
if false { continue }     let mut v27: (P, Option<D>) = (P { a: D(8), b: 8, c: D(18) }, Some(D(6))); }
if true { continue }     show!(7); } for v28 in 0..3u8 { if true { break } } Some(4u8) }).map(|v19| false); E::A(D(6)) }) { E::A(v30) => D(0), E::B(v31, v32) if v32 => D(2), _ => D(0) });
    D(8)
}
fn f5(a0: Vec<E>, a1: Option<P>) -> E {
    E::A(D(4u8))
}
fn main() {
    show!("f0"); let _ = f0(({ false }), mk(1u8));
    show!("f0"); let _ = f0((false || false), D(0));
    show!("f0"); let _ = f0((6 < 4), D(1));
    show!("f0"); let _ = f0(((6usize) == (2usize)), D(1));
    show!("f1"); let _ = f1(app(|_| Some(E::A(D(6))), 4u8));
    show!("f1"); let _ = f1(Some(E::C));
    show!("f1"); let _ = f1(Some(E::B(4, false)));
    show!("f1"); let _ = f1(Some(E::B(4, false)));
    show!("f2"); let _ = f2(Some("yy"), (if true { show!(""); let v10: &'static str = "yy"; (2, 3u8) } else { show!(3u8); show!(7u8); (3, 6u8) }));
    show!("f2"); let _ = f2((Some(2u8)).map(|v11| ""), (1, 4u8));
    show!("f2"); let _ = f2(Some("x"), (2, 8u8));
    show!("f2"); let _ = f2(None::<&'static str>, (match Some(E::C) { Some(v12) => (0, 5u8), None => (3, 1u8) }));
    show!("f3"); let _ = f3((D(7), D(8)), (match E::A(D(6)) { E::A(v16) => true, E::B(v17, v18) if v18 => true, _ => false }), 8u8);
    show!("f3"); let _ = f3((D(8), D(5)), true, 7u8);
    show!("f3"); let _ = f3((D(1), D(2)), true, 7u8);
    show!("f3"); let _ = f3(({ (D(7), D(8)) }), (if false { show!(5u8); true } else { true }), 4u8);
    show!("f4"); let _ = f4(((6u8) as usize), E::B(2u8, false), 5u8);
    show!("f4"); let _ = f4(8usize, (if false { let v34: bool = true; if true { let mut v35: bool = v34;
    let _ = (E::C, 8usize); } E::B(7, true) } else { let v36: Vec<E> = Vec::<E>::new(); let v37: Vec<E> = Vec::<E>::new(); E::B(7, true) }), 3u8);
    show!("f4"); let _ = f4((match Some(4u8) { Some(v38) => 8usize, None => 6usize }), E::B(7, true), 4u8);
    show!("f4"); let _ = f4((if true { show!(3); let mut v39: &'static str = ""; 7usize } else { let v40: Option<Vec<u8>> = Some(Vec::<u8>::new()); let mut v41: &'static str = "yy"; 1usize }), E::B(1, false), 2u8);
    show!("f5"); let _ = f5(Vec::<E>::new(), Some(P { a: D(1), b: 1, c: D(11) }));
    show!("f5"); let _ = f5(Vec::<E>::new(), Some(P { a: D(7), b: 7, c: D(17) }));
    show!("f5"); let _ = f5(({ let mut v42: Vec<E> = Vec::new(); v42.push(E::B(4, false)); v42 }), ({ let v43: i32 = 4; show!(4); Some(P { a: D(2), b: 2, c: D(12) }) }));
    show!("f5"); let _ = f5(({ let mut v44: Vec<E> = Vec::new(); v44.push(E::C); v44 }), ({ Some(P { a: D(8), b: 8, c: D(18) }) }));
}

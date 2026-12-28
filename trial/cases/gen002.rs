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
fn f0(a0: usize) -> Vec<u8> {
    let _ = P { c: (match Some(E::B(4, false)) { Some(v1) => P { a: D(1), b: 1, c: D(11) }, None => P { a: D(4), b: 4, c: D(14) } }).a, b: ((((0u8) * 6u8 % 20) + 5u8) % 60), a: D(5) };
    Vec::<u8>::new()
}
fn f1(a0: P, a1: D, a2: Vec<bool>) -> Vec<bool> {
    a2
}
fn f2(a0: u8) -> Vec<usize> {
    let v12: D = (match (if ((0u8) < (0u8)) { show!(3); Some(D(3)) } else { Some(D(4)) }) { Some(v11) => D(3), None => D(0) });
    Vec::<usize>::new()
}
fn f3(a0: P, a1: (D, E)) -> &'static str {
    for v19 in 0..4u8 { show!(p("x"));
if (true || false) { continue }     let _ = ({ let mut v20: Vec<usize> = Vec::new(); v20.push(((("x").len() + ({ let mut v21: u8 = 6u8; let v23 = |v22: u8| { let _ = Vec::<P>::new(); true }; let _ = v23(5u8); let _ = v23(1); 6usize })) % 60)); v20 }); }
    "x"
}
fn f4(a0: usize, a1: Option<E>) -> u8 {
    let v33: i32 = pick(false, pick((true && true), (if false { let v26 = |v25: u8| { let mut v27: u8 = ((pick((0 < 1), v25, v25)) * 3u8 % 20); ({ let mut v28: Vec<&'static str> = Vec::new(); v28.push((match E::A(D(3)) { E::A(v29) => "", E::B(v30, v31) if v31 => "", _ => "x" })); v28 }) }; let _ = v26(0u8); let _ = v26(8); let _ = D(3); 3 } else { let v32: Vec<i32> = Vec::<i32>::new(); 4 }), 2), 5);
    4u8
}
fn f5(a0: E, a1: (bool, D), a2: bool) -> P {
    let _ = (match Some((P { a: D(3), b: 3, c: D(13) }).b) { Some(v35) => app(|_| ({ let mut v36: Vec<u8> = Vec::new(); v36.push(v35); v36 }), 8u8), None => f0(0usize) });
    let v37: P = app(|_| P { c: (P { a: D(2), b: 2, c: D(12) }).a, b: 8u8, a: D(6) }, 3u8);
    v37
}
fn main() {
    show!("f0"); let _ = f0(("x").len());
    show!("f0"); let _ = f0(((0u8) as usize));
    show!("f0"); let _ = f0((if true { 3usize } else { 3usize }));
    show!("f0"); let _ = f0((match E::C { E::A(v2) => 5usize, E::B(v3, v4) if v4 => 5usize, _ => 3usize }));
    show!("f1"); let _ = f1(P { c: D(6), b: 4u8, a: D(2) }, D(2), Vec::<bool>::new());
    show!("f1"); let _ = f1(P { a: D(3), b: 3, c: D(13) }, (match E::A(D(3)) { E::A(v5) => D(0), E::B(v6, v7) if v7 => D(3), _ => D(2) }), Vec::<bool>::new());
    show!("f1"); let _ = f1(P { c: D(0), b: 4u8, a: D(3) }, D(8), Vec::<bool>::new());
    show!("f1"); let _ = f1((match E::C { E::A(v8) => P { a: D(7), b: 7, c: D(17) }, E::B(v9, v10) if v10 => P { a: D(8), b: 8, c: D(18) }, _ => P { a: D(2), b: 2, c: D(12) } }), D(5), Vec::<bool>::new());
    show!("f2"); let _ = f2((match E::C { E::A(v13) => 0u8, E::B(v14, v15) if v15 => 6u8, _ => 6u8 }));
    show!("f2"); let _ = f2(once(|| 5u8));
    show!("f2"); let _ = f2(p(5u8));
    show!("f2"); let _ = f2((match E::B(7, true) { E::A(v16) => 4u8, E::B(v17, v18) if v18 => v17, _ => 5u8 }));
    show!("f3"); let _ = f3(P { c: D(0), b: 2u8, a: D(2) }, (D(2), E::C));
    show!("f3"); let _ = f3(P { c: D(7), b: 7u8, a: D(1) }, (D(4), E::C));
    show!("f3"); let _ = f3(({ P { a: D(0), b: 0, c: D(10) } }), pick(true, (D(3), E::B(4, false)), (D(8), E::C)));
    show!("f3"); let _ = f3(({ P { a: D(1), b: 1, c: D(11) } }), ({ let v24: D = D(8); (D(2), E::A(D(3))) }));
    show!("f4"); let _ = f4(5usize, Some(E::C));
    show!("f4"); let _ = f4(((8usize) * 7usize % 20), pick(true, Some(E::A(D(0))), Some(E::C)));
    show!("f4"); let _ = f4((match Some(E::B(1, false)) { Some(v34) => 7usize, None => 6usize }), None::<E>);
    show!("f4"); let _ = f4(pick(false, 5usize, 3usize), Some(E::A(D(3))));
    show!("f5"); let _ = f5(E::B(0u8, false), (true, D(1)), false);
    show!("f5"); let _ = f5(E::A(D(5)), (true, D(8)), true);
    show!("f5"); let _ = f5((match Some(Some(E::A(D(3)))) { Some(v38) => E::C, None => E::C }), (true, D(2)), true);
    show!("f5"); let _ = f5(E::C, (true, D(2)), false);
}

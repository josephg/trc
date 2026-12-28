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
fn f0(a0: E, a1: P, a2: u8) -> D {
    show!(a2);
    let _ = pick(((2 < 0) && ((7usize) < (0usize))), ({ Some(D(1)) }), None::<D>);
    D(5)
}
fn f1(a0: i32, a1: (D, D)) -> Vec<u8> {
    ({ let mut v1: Vec<u8> = Vec::new(); v1.push(((2u8 + 1u8) % 60)); v1 })
}
fn f2() -> Option<u8> {
    let v9: bool = (((once(|| 3u8)) < (0u8)) && (match (match E::C { E::A(v2) => None::<Option<usize>>, E::B(v3, v4) if v4 => Some(Some(0usize)), _ => Some(Some(0usize)) }) { Some(v5) => (match E::C { E::A(v6) => false, E::B(v7, v8) if v8 => v8, _ => false }), None => true }));
    Some(6u8)
}
fn f3() -> (bool, D) {
    let _ = (match Some(({ let mut v10: Vec<D> = Vec::new(); v10.push(D(8)); v10 })) { Some(v11) => ({ let mut v12: Vec<P> = Vec::new(); v12.push(P { c: D(6), b: 2u8, a: D(2) }); v12 }), None => (if false { Vec::<P>::new() } else { let mut v13: Option<u8> = Some(5u8); Vec::<P>::new() }) });
    (false, D(1))
}
fn f4(a0: Vec<usize>, a1: usize) -> D {
    if let Some(v14) = app(|_| pick(false, None::<D>, Some(D(5))), 8u8) { let _ = app(|_| (match (if true { Some(2usize) } else { let v18: bool = (match E::B(4, false) { E::A(v15) => true, E::B(v16, v17) if v17 => true, _ => false }); None::<usize> }) { Some(v19) => P { a: D(8), b: 8, c: D(18) }, None => P { a: D(4), b: 4, c: D(14) } }), 1u8);
    let _ = Some(0u8); }
    D(7)
}
fn f5(a0: D, a1: u8, a2: i32) -> usize {
    ({ (match E::B(4, false) { E::A(v24) => 7usize, E::B(v25, v26) if v26 => 2usize, _ => 2usize }) })
}
fn main() {
    show!("f0"); let _ = f0(E::A(D(1)), P { c: D(5), b: 1u8, a: D(1) }, 7u8);
    show!("f0"); let _ = f0(E::B(3u8, true), P { a: D(5), b: 5, c: D(15) }, 4u8);
    show!("f0"); let _ = f0(E::A(D(5)), P { a: D(1), b: 1, c: D(11) }, 1u8);
    show!("f0"); let _ = f0(E::A(D(2)), P { c: D(2), b: 4u8, a: D(3) }, 4u8);
    show!("f1"); let _ = f1(0, (D(1), D(7)));
    show!("f1"); let _ = f1(8, (D(6), D(2)));
    show!("f1"); let _ = f1(1, (D(1), D(7)));
    show!("f1"); let _ = f1((0 * 5 % 20), (D(3), D(7)));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(({ let mut v20: Vec<usize> = Vec::new(); v20.push(5usize); v20 }), ((1usize + 6usize) % 60));
    show!("f4"); let _ = f4((if false { Vec::<usize>::new() } else { Vec::<usize>::new() }), 5usize);
    show!("f4"); let _ = f4(({ let mut v21: Vec<usize> = Vec::new(); v21.push(4usize); v21 }), (7 as usize));
    show!("f4"); let _ = f4(({ let mut v22: Vec<usize> = Vec::new(); v22.push(3usize); v22 }), (match Some(None::<E>) { Some(v23) => 4usize, None => 2usize }));
    show!("f5"); let _ = f5((match E::C { E::A(v27) => D(0), E::B(v28, v29) if v29 => D(1), _ => D(2) }), 5u8, 0);
    show!("f5"); let _ = f5(once(|| D(4)), (D(0)).eat(), 3);
    show!("f5"); let _ = f5(once(|| D(5)), (match E::A(D(6)) { E::A(v30) => 7u8, E::B(v31, v32) if v32 => v31, _ => 5u8 }), 1);
    show!("f5"); let _ = f5((match E::B(7, true) { E::A(v33) => D(7), E::B(v34, v35) if v35 => D(2), _ => D(7) }), 8u8, 8);
}

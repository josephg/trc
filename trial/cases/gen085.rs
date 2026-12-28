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
fn f0(a0: usize, a1: u8) -> usize {
    a0
}
fn f1(a0: (E, bool), a1: E, a2: P) -> Vec<u8> {
    ({ let mut v9: Vec<u8> = Vec::new(); v9.push(5u8); v9 })
}
fn f2() -> usize {
    let mut v15: Vec<u8> = ({ let mut v14: Vec<u8> = Vec::new(); v14.push(1u8); v14 });
    p(p(6usize))
}
fn f3(a0: Option<D>, a1: Option<usize>, a2: Option<bool>) -> E {
    if (if true { false } else { if pick(false, true, false) { return E::A(D(0)); } let v17 = |v16: u8| { show!(1); 2usize }; let _ = v17(1u8); let _ = v17(5); false }) { return E::A(D(0)); }
    E::A(D(0))
}
fn f4(a0: D, a1: D, a2: u8) -> bool {
    for v24 in 0..2u8 { show!(a2); }
    let _ = (match ({ let v25: (u8, (D, D)) = once(|| (((7u8) * 1u8 % 20), (D(4), D(1)))); E::A(a1) }) { E::A(v26) => once(|| app(|_| Vec::<bool>::new(), 1u8)), E::B(v27, v28) if v28 => ({ let mut v29: Vec<bool> = Vec::new(); v29.push(!v28); v29 }), _ => (match (match E::B(7, true) { E::A(v30) => E::B(1, false), E::B(v31, v32) if v32 => E::C, _ => E::A(D(0)) }) { E::A(v33) => Vec::<bool>::new(), E::B(v34, v35) if v35 => Vec::<bool>::new(), _ => Vec::<bool>::new() }) });
    false
}
fn f5(a0: Option<&'static str>) -> usize {
    app(|_| p(1usize), 1u8)
}
fn main() {
    show!("f0"); let _ = f0((match E::C { E::A(v1) => 4usize, E::B(v2, v3) if v3 => 5usize, _ => 6usize }), 1u8);
    show!("f0"); let _ = f0(("x").len(), ({ let v4: i32 = 8; let v6 = |v5: u8| { for v7 in 0..2u8 { for v8 in 0..3u8 { show!(v5);
    let _ = Some(D(0)); } } 4u8 }; let _ = v6(1u8); let _ = v6(4); 1u8 }));
    show!("f0"); let _ = f0(p(3usize), (D(2)).eat());
    show!("f0"); let _ = f0(0usize, p(4u8));
    show!("f1"); let _ = f1((if false { (E::A(D(6)), true) } else { let mut v10: u8 = 0u8; (E::A(D(0)), true) }), E::C, P { a: D(1), b: 1, c: D(11) });
    show!("f1"); let _ = f1(pick(false, (E::B(4, false), true), (E::B(4, false), true)), E::A(D(3)), P { a: D(7), b: 7, c: D(17) });
    show!("f1"); let _ = f1((if false { (E::C, false) } else { if false { show!(8usize); } (E::A(D(0)), false) }), E::B(4, false), P { a: D(2), b: 2, c: D(12) });
    show!("f1"); let _ = f1((match E::A(D(6)) { E::A(v11) => (E::B(1, false), true), E::B(v12, v13) if v13 => (E::B(4, false), false), _ => (E::A(D(6)), false) }), E::A(D(0)), P { a: D(4), b: 4, c: D(14) });
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(({ let v18: bool = false; let _ = D(3); None::<D> }), None::<usize>, Some(true));
    show!("f3"); let _ = f3(Some(D(8)), (if true { let mut v19: E = E::A(D(0)); Some(2usize) } else { if false { show!(6usize); } else { for v20 in 0..3u8 { show!(true);
    let v22 = |v21: u8| { P { a: D(0), b: 0, c: D(10) } }; let _ = v22(2u8); let _ = v22(5); } } Some(8usize) }), Some(false));
    show!("f3"); let _ = f3(None::<D>, Some(2usize), None::<bool>);
    show!("f3"); let _ = f3(Some(D(2)), (match None::<bool> { Some(v23) => None::<usize>, None => None::<usize> }), None::<bool>);
    show!("f4"); let _ = f4(D(2u8), D(6u8), 1u8);
    show!("f4"); let _ = f4(mk(6u8), (match E::B(1, false) { E::A(v36) => D(2), E::B(v37, v38) if v38 => D(2), _ => D(6) }), 1u8);
    show!("f4"); let _ = f4(({ D(6) }), (match E::C { E::A(v39) => D(2), E::B(v40, v41) if v41 => D(2), _ => D(0) }), 5u8);
    show!("f4"); let _ = f4(mk(4u8), pick(true, D(0), D(1)), 3u8);
    show!("f5"); let _ = f5(Some("yy"));
    show!("f5"); let _ = f5(pick(false, None::<&'static str>, Some("x")));
    show!("f5"); let _ = f5(Some("x"));
    show!("f5"); let _ = f5(Some(""));
}

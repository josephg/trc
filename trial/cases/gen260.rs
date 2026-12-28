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
fn f0(a0: E, a1: Vec<bool>) -> D {
    let mut v14: (i32, &'static str) = ((match pick(false, Some(Some(8u8)), Some(Some(5u8))) { Some(v1) => (match E::A(D(0)) { E::A(v2) => 0, E::B(v3, v4) if v4 => 1, _ => 0 }), None => (if false { 0 } else { if ((pick(true, 5u8, 7u8)) < (p(2u8))) { let v10: Vec<D> = ({ let mut v5: Vec<D> = Vec::new(); v5.push((match E::A(D(4)) { E::A(v6) => v6, E::B(v7, v8) if v8 => (match None::<D> { Some(v9) => v9, None => D(4) }), _ => pick(true, D(5), D(3)) })); v5 });
    if app(|_| (true && false), 7u8) { for v11 in 0..4u8 { let v13 = |v12: u8| { v11 }; let _ = v13(3u8); let _ = v13(8);
if true { continue }     show!(v11); } } else { if false { return D(8); } } } 7 }) }), "");
    D(7)
}
fn f1() -> Vec<u8> {
    pick(false, Vec::<u8>::new(), Vec::<u8>::new())
}
fn f2(a0: (u8, u8)) -> &'static str {
    p("yy")
}
fn f3(a0: Vec<D>, a1: (bool, E), a2: (usize, P)) -> E {
    ({ (if true { let mut v19: E = E::C; v19 } else { E::B(4, false) }) })
}
fn f4() -> D {
    mk(pick(true, 1u8, 0u8))
}
fn f5(a0: P, a1: D, a2: u8) -> D {
    for v23 in 0..4u8 { if (match E::A(D(3)) { E::A(v24) => (1 < 7), E::B(v25, v26) if v26 => (false || v26), _ => (true || true) }) { let v28 = |v27: u8| { show!(once(|| !false)); let _ = D(8); None::<P> }; let _ = v28(0u8); let _ = v28(3);
    show!(5); } else { let mut v29: E = E::B(7, true); }
    let v31 = |v30: u8| { let mut v32: (E, (bool, P)) = (E::A(D(0)), (true, P { a: D(4), b: 4, c: D(14) })); show!(1usize); (D(5), D(2)) }; let _ = v31(1u8); let _ = v31(2); }
    a1
}
fn main() {
    show!("f0"); let _ = f0(E::A(D(2)), Vec::<bool>::new());
    show!("f0"); let _ = f0(E::B(4, false), Vec::<bool>::new());
    show!("f0"); let _ = f0(E::B(3u8, true), Vec::<bool>::new());
    show!("f0"); let _ = f0(E::B(7u8, false), Vec::<bool>::new());
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((1u8, 2u8));
    show!("f2"); let _ = f2((if true { let _ = P { a: D(7), b: 7, c: D(17) }; (1u8, 5u8) } else { let v15: (Option<&'static str>, Vec<D>) = (Some(""), Vec::<D>::new()); (8u8, 5u8) }));
    show!("f2"); let _ = f2((5u8, 8u8));
    show!("f2"); let _ = f2((match E::B(4, false) { E::A(v16) => (8u8, 7u8), E::B(v17, v18) if v18 => (1u8, 6u8), _ => (8u8, 2u8) }));
    show!("f3"); let _ = f3(({ Vec::<D>::new() }), once(|| (true, E::C)), (5usize, P { a: D(7), b: 7, c: D(17) }));
    show!("f3"); let _ = f3(({ let mut v20: Vec<D> = Vec::new(); v20.push(D(5)); v20 }), (match Some(D(1)) { Some(v21) => (false, E::C), None => (true, E::C) }), (3usize, P { a: D(2), b: 2, c: D(12) }));
    show!("f3"); let _ = f3(({ let mut v22: Vec<D> = Vec::new(); v22.push(D(1)); v22 }), pick(true, (true, E::C), (true, E::C)), (2usize, P { a: D(5), b: 5, c: D(15) }));
    show!("f3"); let _ = f3(Vec::<D>::new(), (true, E::C), (5usize, P { a: D(5), b: 5, c: D(15) }));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((match E::B(1, false) { E::A(v33) => P { a: D(7), b: 7, c: D(17) }, E::B(v34, v35) if v35 => P { a: D(8), b: 8, c: D(18) }, _ => P { a: D(7), b: 7, c: D(17) } }), D(1), 6u8);
    show!("f5"); let _ = f5(P { c: D(6), b: 7u8, a: D(6) }, D(0), 7u8);
    show!("f5"); let _ = f5(pick(true, P { a: D(7), b: 7, c: D(17) }, P { a: D(6), b: 6, c: D(16) }), D(2), 4u8);
    show!("f5"); let _ = f5(P { c: D(6), b: 0u8, a: D(1) }, D(1), 1u8);
}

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
fn f0() -> P {
    once(|| P { c: D(2), b: 0u8, a: D(5) })
}
fn f1(a0: (&'static str, E), a1: bool) -> usize {
    pick((match None::<(D, D)> { Some(v1) => a1, None => true }), 0usize, 3usize)
}
fn f2(a0: bool) -> D {
    if a0 { if (a0 || true) { let v11 = |v10: u8| { show!(4usize); Vec::<D>::new() }; let _ = v11(2u8); let _ = v11(4);
    let v13 = |v12: u8| { let _ = (4u8, 3usize); if false { let v14: (Vec<P>, (P, u8)) = (Vec::<P>::new(), (P { a: D(4), b: 4, c: D(14) }, 7u8));
    let _ = P { a: D(6), b: 6, c: D(16) }; } else { let _ = Vec::<u8>::new(); } "" }; let _ = v13(4u8); let _ = v13(8); }
    if a0 { for v15 in 0..4u8 { for v16 in 0..2u8 { let mut v17: P = P { a: D(4), b: 4, c: D(14) };
if a0 { break }     let v18: &'static str = ""; }
if a0 { continue }     let mut v19: E = E::A(D(0)); }
    let v20: usize = 4usize; } else {  } }
    D(8)
}
fn f3(a0: u8) -> usize {
    let mut v24: bool = ((pick(true, true, false)) && (match pick(false, E::B(1, false), E::A(D(6))) { E::A(v21) => (true && true), E::B(v22, v23) if v23 => ((6u8) == v22), _ => ((3usize) < (1usize)) }));
    3usize
}
fn f4(a0: (usize, bool), a1: P, a2: D) -> D {
    if true { return a2; }
    let _ = (if (match Some(Vec::<D>::new()) { Some(v27) => !false, None => pick(false, true, true) }) { let v32: &'static str = once(|| (match Some((P { a: D(2), b: 2, c: D(12) }, true)) { Some(v28) => app(|_| "yy", 1u8), None => (match E::C { E::A(v29) => "yy", E::B(v30, v31) if v31 => "x", _ => "" }) })); if (false && true) { return (match E::C { E::A(v33) => D(8), E::B(v34, v35) if v35 => a2, _ => D(1) }); } a2 } else { if app(|_| (false || false), 4u8) { show!((if (match E::A(D(2)) { E::A(v36) => true, E::B(v37, v38) if v38 => true, _ => true }) { "x" } else { for v39 in 0..2u8 { let _ = E::B(1, false);
    let v41 = |v40: u8| { (2, P { a: D(4), b: 4, c: D(14) }) }; let _ = v41(6u8); let _ = v41(6); } "x" }));
    let _ = D(0); } else {  } D(1) });
    D(0)
}
fn f5(a0: E, a1: u8, a2: &'static str) -> P {
    (match a0 { E::A(v45) => P { c: v45, b: a1, a: D(7) }, E::B(v46, v47) if v47 => P { a: D(8), b: 8, c: D(18) }, _ => P { a: D(3), b: 3, c: D(13) } })
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((if true { ("yy", E::B(7, true)) } else { if true { show!(6);
    let v3 = |v2: u8| { Some(D(1)) }; let _ = v3(5u8); let _ = v3(2); } else { show!(1usize); } ("yy", E::C) }), false);
    show!("f1"); let _ = f1((match E::B(7, true) { E::A(v4) => ("", E::C), E::B(v5, v6) if v6 => ("yy", E::A(D(0))), _ => ("yy", E::B(7, true)) }), true);
    show!("f1"); let _ = f1((match E::B(4, false) { E::A(v7) => ("", E::B(1, false)), E::B(v8, v9) if v9 => ("yy", E::B(7, true)), _ => ("", E::B(4, false)) }), true);
    show!("f1"); let _ = f1(pick(true, ("", E::C), ("x", E::B(4, false))), false);
    show!("f2"); let _ = f2(({ false }));
    show!("f2"); let _ = f2((if true { true } else { true }));
    show!("f2"); let _ = f2((true && true));
    show!("f2"); let _ = f2((true || false));
    show!("f3"); let _ = f3(0u8);
    show!("f3"); let _ = f3((match None::<D> { Some(v25) => 1u8, None => 7u8 }));
    show!("f3"); let _ = f3((match Some(E::B(7, true)) { Some(v26) => 0u8, None => 5u8 }));
    show!("f3"); let _ = f3((P { a: D(7), b: 7, c: D(17) }).b);
    show!("f4"); let _ = f4((7usize, true), P { a: D(4), b: 4, c: D(14) }, D(0));
    show!("f4"); let _ = f4((2usize, true), P { a: D(4), b: 4, c: D(14) }, D(7));
    show!("f4"); let _ = f4((match E::C { E::A(v42) => (8usize, true), E::B(v43, v44) if v44 => (8usize, true), _ => (4usize, true) }), P { a: D(8), b: 8, c: D(18) }, D(3));
    show!("f4"); let _ = f4(once(|| (0usize, true)), P { c: D(8), b: 7u8, a: D(4) }, D(7));
    show!("f5"); let _ = f5((if true { E::B(1, false) } else { E::A(D(6)) }), 4u8, "x");
    show!("f5"); let _ = f5(E::C, ((5u8) * 6u8 % 20), "yy");
    show!("f5"); let _ = f5(E::A(D(5)), 2u8, "");
    show!("f5"); let _ = f5(E::A(D(4)), ((4u8 + 2u8) % 60), "x");
}

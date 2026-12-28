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
fn f0() -> bool {
    let mut v1: u8 = risk((once(|| P { a: D(4), b: 4, c: D(14) })).b);
    true
}
fn f1() -> D {
    if let Some(v3) = pick((match Some(7usize) { Some(v2) => true, None => true }), Some(P { a: D(7), b: 7, c: D(17) }), Some(P { a: D(2), b: 2, c: D(12) })) { let mut v6: Option<i32> = pick(app(|_| (7 < 2), 3u8), once(|| Some(1)), (match ({ Some(D(7)) }) { Some(v4) => (Some(5u8)).map(|v5| 8), None => pick(true, None::<i32>, Some(4)) }));
    let mut v11: D = mk((match (match Some(3) { Some(v7) => E::C, None => E::B(4, false) }) { E::A(v8) => pick(false, 2u8, 4u8), E::B(v9, v10) if v10 => v9, _ => ((3usize) as u8) })); }
    let v13: (D, u8) = ((match None::<&'static str> { Some(v12) => D(7), None => D(2) }), 7u8);
    let _ = D(({ ((6usize) as u8) }));
    let _ = P { c: D(4u8), b: once(|| 8u8), a: mk(3u8) };
    let v26: D = (match (match Some(Vec::<E>::new()) { Some(v14) => once(|| None::<Option<D>>), None => (if false { let _ = pick(f0(), E::A(D(7)), E::B((match E::A(D(3)) { E::A(v15) => 7u8, E::B(v16, v17) if v17 => v16, _ => 1u8 }), ((6usize) < (6usize)))); let v24: D = mk((if pick(true, true, false) { let _ = Some((match ({ Some("") }) { Some(v18) => ((3u8 + 0u8) % 60), None => ({ let v20 = |v19: u8| { ((match Some(E::A(D(3))) { Some(v21) => D(5), None => D(3) }), (if true { true } else { let _ = P { c: (P { a: D(7), b: 7, c: D(17) }).a, b: risk(({ let _ = (({ v19 }), mk(v19)); 2u8 })), a: D(((3u8 + v19) % 60)) }; false })) }; let _ = v20(5u8); let _ = v20(4); let v23 = |v22: u8| { show!(8); show!(4usize); (D(6), 4) }; let _ = v23(2u8); let _ = v23(1); 6u8 }) })); 7u8 } else { 5u8 })); Some(None::<D>) } else { Some(Some(D(5))) }) }) { Some(v25) => D(5), None => D(3) });
    v26
}
fn f2(a0: E, a1: D, a2: Vec<P>) -> &'static str {
    let mut v31: u8 = (P { c: (if true { show!(pick(f0(), !(if false { false } else { let mut v30: Option<E> = (if !(match None::<P> { Some(v27) => true, None => true }) { Some(E::B(4, false)) } else { let v29 = |v28: u8| { show!(5usize); D(1) }; let _ = v29(1u8); let _ = v29(6); None::<E> }); false }), false)); a1 } else { if true { return "yy"; } D(0) }), b: 8u8, a: D(7) }).b;
    "x"
}
fn f3(a0: Vec<bool>, a1: Vec<u8>, a2: &'static str) -> bool {
    if let Some(v36) = Some(Vec::<i32>::new()) { if (match E::C { E::A(v37) => true, E::B(v38, v39) if v39 => false, _ => false }) { return false; }
    let mut v40: Option<D> = None::<D>; }
    false
}
fn f4() -> (E, u8) {
    let v48: u8 = (match Some(mk(2u8)) { Some(v46) => (if (4 < 0) { let v47: u8 = 2u8; v47 } else { let _ = P { a: D(6), b: 6, c: D(16) }; 2u8 }), None => 5u8 });
    (E::A(D(0)), 6u8)
}
fn f5(a0: E, a1: E, a2: Option<E>) -> bool {
    let v50 = |v49: u8| { (pick(true, None::<u8>, Some(2u8))).map(|v51| (P { a: D(5), b: 5, c: D(15) }).b) }; let _ = v50(2u8); let _ = v50(3);
    let mut v52: &'static str = ({ ({ p("yy") }) });
    f0()
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((match None::<D> { Some(v32) => E::B(4, false), None => E::B(4, false) }), D(6), Vec::<P>::new());
    show!("f2"); let _ = f2((match E::B(7, true) { E::A(v33) => E::A(D(6)), E::B(v34, v35) if v35 => E::C, _ => E::B(7, true) }), D(3), Vec::<P>::new());
    show!("f2"); let _ = f2(pick(true, E::B(7, true), E::B(7, true)), D(6), Vec::<P>::new());
    show!("f2"); let _ = f2(E::A(D(6)), mk(0u8), Vec::<P>::new());
    show!("f3"); let _ = f3(({ let mut v41: Vec<bool> = Vec::new(); v41.push(true); v41 }), once(|| Vec::<u8>::new()), "x");
    show!("f3"); let _ = f3(({ let mut v42: Vec<bool> = Vec::new(); v42.push(false); v42 }), (match Some(P { a: D(4), b: 4, c: D(14) }) { Some(v43) => Vec::<u8>::new(), None => Vec::<u8>::new() }), "x");
    show!("f3"); let _ = f3(({ let v44: usize = 8usize; Vec::<bool>::new() }), Vec::<u8>::new(), "x");
    show!("f3"); let _ = f3(({ Vec::<bool>::new() }), ({ let mut v45: Vec<u8> = Vec::new(); v45.push(2u8); v45 }), "");
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((match E::C { E::A(v53) => E::A(D(3)), E::B(v54, v55) if v55 => E::C, _ => E::C }), E::C, Some(E::B(1, false)));
    show!("f5"); let _ = f5(E::B(1u8, true), E::A(D(6)), None::<E>);
    show!("f5"); let _ = f5(E::A(D(3)), (if false { E::C } else { for v56 in 0..3u8 { for v57 in 0..2u8 { show!(v56); } } E::B(1, false) }), Some(E::A(D(0))));
    show!("f5"); let _ = f5((match E::B(7, true) { E::A(v58) => E::C, E::B(v59, v60) if v60 => E::B(4, false), _ => E::B(7, true) }), E::C, Some(E::B(1, false)));
}

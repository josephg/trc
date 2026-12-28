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
fn f0() -> Option<i32> {
    ({ let mut v1: P = P { a: D(3), b: 3, c: D(13) }; Some(6) })
}
fn f1() -> bool {
    let mut v6: u8 = ({ let v2: usize = p(((8u8) as usize)); pick((6 == 0), (match E::A(D(0)) { E::A(v3) => 8u8, E::B(v4, v5) if v5 => v4, _ => 1u8 }), ({ 2u8 })) });
    show!(risk((app(|_| P { a: D(8), b: 8, c: D(18) }, 0u8)).b));
    let v14: bool = ((0usize) < (match (if false { let mut v10: D = D((match E::B(7, true) { E::A(v7) => v6, E::B(v8, v9) if v9 => v6, _ => 1u8 })); if let Some(v11) = Some(None::<E>) { let v12: u8 = v6; } Some(true) } else { if true { return false; } v6 = 5u8; Some(true) }) { Some(v13) => 7usize, None => 8usize }));
    false
}
fn f2(a0: bool, a1: u8) -> D {
    if let Some(v15) = ({ None::<u8> }) { show!(((match None::<Vec<usize>> { Some(v16) => P { a: D(8), b: 8, c: D(18) }, None => P { a: D(7), b: 7, c: D(17) } }).c).eat());
    for v17 in 0..3u8 { let v18: u8 = 2u8;
    if let Some(v19) = Some(false) { let mut v20: E = E::C;
    let _ = P { a: D(2), b: 2, c: D(12) }; } } }
    D(7)
}
fn f3(a0: Option<u8>) -> u8 {
    if let Some(v21) = Some(E::C) { if let Some(v24) = (Some(3u8)).map(|v22| (match Some((1u8, 7u8)) { Some(v23) => 5u8, None => v22 })) { if let Some(v25) = pick(!false, Some(Vec::<usize>::new()), None::<Vec<usize>>) { if ((true || false) || true) { let _ = P { c: D(v24), b: p(v24), a: (if (3 == 8) { show!((if (v24 < v24) { show!(pick(({ let mut v30: (usize, usize) = (if (match Some(E::A(D(0))) { Some(v26) => (v24 < (7u8)), None => app(|_| true, 3u8) }) { (if (v24 < (1u8)) { (3usize, 7usize) } else { ({ (1usize, 1usize) }) }) } else { show!(({ v24 })); ((match v21 { E::A(v27) => 3usize, E::B(v28, v29) if v29 => 2usize, _ => 1usize }), 8usize) }); (match a0 { Some(v31) => true, None => true }) }), ((pick(true, false, false)) && ((3u8) == v24)), (match ({ show!(app(|_| v24, 6u8)); None::<E> }) { Some(v32) => (5 < 3), None => !false }))); let mut v53: &'static str = (if (match E::B(4, false) { E::A(v33) => (if false { false } else { let mut v36: (Vec<bool>, u8) = app(|_| pick(f1(), pick(true, (Vec::<bool>::new(), 0u8), (Vec::<bool>::new(), 8u8)), (Vec::<bool>::new(), 2u8)), 0u8); true }), E::B(v34, v35) if v35 => v35, _ => f1() }) { p("") } else { for v37 in 0..2u8 { let v39 = |v38: u8| { Some(D(v37)) }; let _ = v39(3u8); let _ = v39(4);
    let v41 = |v40: u8| { for v42 in 0..2u8 { show!((match Some(D(3)) { Some(v43) => 6usize, None => ({ ((5usize + 4usize) % 60) }) }));
if ({ let _ = mk(v42); true }) { break }     let _ = (D(v40), (match (match Some(Vec::<u8>::new()) { Some(v44) => Some(P { a: D(6), b: 6, c: D(16) }), None => Some(P { a: D(1), b: 1, c: D(11) }) }) { Some(v45) => E::A(D(0)), None => E::A(D(0)) })); } (match E::C { E::A(v46) => ({ Vec::<bool>::new() }), E::B(v47, v48) if v48 => ({ let _ = ({ let mut v49: Vec<bool> = Vec::new(); v49.push(v48); v49 }); let _ = ({ let mut v50: Vec<D> = Vec::new(); v50.push((P { a: D(4), b: 4, c: D(14) }).c); v50 }); Vec::<bool>::new() }), _ => ({ let mut v51: Vec<bool> = Vec::new(); v51.push(true); v51 }) }) }; let _ = v41(8u8); let _ = v41(4); } (match Some(D(1)) { Some(v52) => "x", None => p("") }) }); ((match a0 { Some(v54) => 2usize, None => 5usize }) < (match E::A(D(6)) { E::A(v55) => 3usize, E::B(v56, v57) if v57 => 1usize, _ => 6usize })) } else { show!(v24); if false { return ((v24 + 0u8) % 60); } (match (if false { for v58 in 0..4u8 { if (if (true || true) { true } else { true }) { let _ = D(1);
    show!(2u8); } else {  }
    for v59 in 0..4u8 { let v61 = |v60: u8| { if false { let mut v62: bool = true;
    if v62 { show!(v58);
    let v64 = |v63: u8| { show!(3); let v65: P = P { a: D(7), b: 7, c: D(17) }; true }; let _ = v64(4u8); let _ = v64(8); } } let _ = P { a: D(3), b: 3, c: D(13) }; Some(true) }; let _ = v61(7u8); let _ = v61(6);
if false { continue }     let _ = D(6); } } None::<E> } else { show!(7usize); Some(E::B(4, false)) }) { Some(v66) => true, None => true }) })); D(2) } else { if true { return v24; } D(8) }) }; }
    let v67: (D, E) = (D(2), E::C); }
    if let Some(v68) = Some((3, 3usize)) { if true { let v69: Vec<(D, &'static str)> = Vec::<(D, &'static str)>::new();
    let v70: E = E::A(D(3)); }
    let _ = P { a: D(7), b: 7, c: D(17) }; } }
    if true { return 0u8; } }
    2u8
}
fn f4(a0: D, a1: bool) -> P {
    (match (if false { Some(7u8) } else { Some(4u8) }) { Some(v73) => P { a: D(3), b: 3, c: D(13) }, None => P { a: D(5), b: 5, c: D(15) } })
}
fn f5() -> Option<usize> {
    Some(("").len())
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
    show!("f2"); let _ = f2((5 < 2), 3u8);
    show!("f2"); let _ = f2(pick(true, false, true), 6u8);
    show!("f2"); let _ = f2(((4u8) == (8u8)), 3u8);
    show!("f2"); let _ = f2(pick(false, true, false), 6u8);
    show!("f3"); let _ = f3(once(|| Some(8u8)));
    show!("f3"); let _ = f3((Some(7u8)).map(|v71| 6u8));
    show!("f3"); let _ = f3(None::<u8>);
    show!("f3"); let _ = f3((None::<u8>).map(|v72| 7u8));
    show!("f4"); let _ = f4(mk(7u8), ((7u8) < (0u8)));
    show!("f4"); let _ = f4(D(7u8), (8 == 1));
    show!("f4"); let _ = f4(f2(true, 8u8), true);
    show!("f4"); let _ = f4(mk(6u8), false);
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

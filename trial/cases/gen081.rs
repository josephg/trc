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
fn f0(a0: E, a1: D) -> Vec<i32> {
    if (match Some(E::A(D(3))) { Some(v1) => false, None => true }) { return ({ let mut v2: Vec<i32> = Vec::new(); v2.push(6); v2 }); }
    let v4 = |v3: u8| { show!((match E::A(D(3)) { E::A(v5) => 2, E::B(v6, v7) if v7 => 4, _ => 8 })); D(2) }; let _ = v4(8u8); let _ = v4(5);
    Vec::<i32>::new()
}
fn f1(a0: P, a1: usize) -> P {
    for v12 in 0..2u8 { let _ = D(v12);
if (8 < 3) { break }     let _ = P { a: D(0), b: 0, c: D(10) }; }
    P { a: D(3), b: 3, c: D(13) }
}
fn f2(a0: &'static str, a1: D, a2: usize) -> Vec<P> {
    show!((match (match E::B(5u8, false) { E::A(v16) => E::C, E::B(v17, v18) if v18 => E::C, _ => E::C }) { E::A(v19) => true, E::B(v20, v21) if v21 => v21, _ => true }));
    Vec::<P>::new()
}
fn f3(a0: bool, a1: usize) -> &'static str {
    if a0 { return p(""); }
    let _ = (match E::A(mk(2u8)) { E::A(v27) => app(|_| E::B(1, false), 8u8), E::B(v28, v29) if v29 => ({ let mut v30: bool = true; E::B(4, false) }), _ => E::B(1, false) });
    ""
}
fn f4(a0: Option<u8>) -> u8 {
    if let Some(v32) = Some(({ let mut v31: Vec<u8> = Vec::new(); v31.push(4u8); v31 })) { let v53: usize = app(|_| ({ let mut v52: Vec<Vec<u8>> = (match E::B(risk(2u8), true) { E::A(v33) => ({ let mut v36: Vec<Vec<u8>> = Vec::new(); v36.push((if true { Vec::<u8>::new() } else { let mut v51: Vec<D> = (match a0 { Some(v37) => pick(false, (if true { Vec::<D>::new() } else { let mut v42: Option<Option<i32>> = app(|_| (match E::B(7u8, false) { E::A(v38) => Some(Some(2)), E::B(v39, v40) if v40 => (match Some(D(1)) { Some(v41) => Some(Some(6)), None => Some(None::<i32>) }), _ => Some(None::<i32>) }), 1u8); for v43 in 0..4u8 { let _ = ((if false { let v45 = |v44: u8| { show!((match E::A(D(2)) { E::A(v46) => p("yy"), E::B(v47, v48) if v48 => p("x"), _ => p("x") })); (match Some(Some("x")) { Some(v49) => None::<bool>, None => Some(true) }) }; let _ = v45(4u8); let _ = v45(4); true } else { true }), true);
    let mut v50: Option<usize> = None::<usize>; } Vec::<D>::new() }), Vec::<D>::new()), None => Vec::<D>::new() }); Vec::<u8>::new() })); v36 }), E::B(v34, v35) if v35 => Vec::<Vec<u8>>::new(), _ => Vec::<Vec<u8>>::new() }); 5usize }), 3u8); }
    2u8
}
fn f5(a0: u8, a1: Option<u8>) -> Option<i32> {
    let mut v67: D = (if app(|_| true, 6u8) { show!(2u8); pick(({ let v56: Option<D> = Some(app(|_| (match Some(Some(true)) { Some(v55) => D(5), None => D(6) }), 6u8)); false }), D(5), D(3)) } else { let v57: (P, i32) = (P { a: D(6), b: 6, c: D(16) }, 4); let v59 = |v58: u8| { let v61 = |v60: u8| { 3 }; let _ = v61(1u8); let _ = v61(5); let v63 = |v62: u8| { let v65 = |v64: u8| { let mut v66: D = D(6); 6usize }; let _ = v65(0u8); let _ = v65(0); 2 }; let _ = v63(0u8); let _ = v63(8); P { a: D(4), b: 4, c: D(14) } }; let _ = v59(7u8); let _ = v59(2); D(5) });
    Some(3)
}
fn main() {
    show!("f0"); let _ = f0(({ show!(0usize); E::C }), D(0));
    show!("f0"); let _ = f0(({ if true { if true { for v8 in 0..2u8 { let _ = E::B(4, false);
if true { continue }     show!(3); }
    show!(3u8); }
    let v9: u8 = 0u8; } let _ = Vec::<D>::new(); E::C }), D(0));
    show!("f0"); let _ = f0(E::B(1u8, true), D(1));
    show!("f0"); let _ = f0(({ let v10: Option<bool> = Some(true); let mut v11: bool = false; E::C }), D(3));
    show!("f1"); let _ = f1((match E::A(D(3)) { E::A(v13) => P { a: D(8), b: 8, c: D(18) }, E::B(v14, v15) if v15 => P { a: D(8), b: 8, c: D(18) }, _ => P { a: D(0), b: 0, c: D(10) } }), 7usize);
    show!("f1"); let _ = f1(P { c: D(4), b: 7u8, a: D(3) }, 1usize);
    show!("f1"); let _ = f1((if true { show!(3usize); P { a: D(7), b: 7, c: D(17) } } else { let _ = Vec::<i32>::new(); P { a: D(5), b: 5, c: D(15) } }), 5usize);
    show!("f1"); let _ = f1(P { c: D(2), b: 1u8, a: D(1) }, 5usize);
    show!("f2"); let _ = f2((match E::C { E::A(v22) => "yy", E::B(v23, v24) if v24 => "", _ => "yy" }), D(2), 6usize);
    show!("f2"); let _ = f2((if false { if false { let _ = Some(5usize);
    let _ = E::B(4, false); } let mut v25: P = P { a: D(2), b: 2, c: D(12) }; "" } else { for v26 in 0..3u8 { if false { break }     let _ = D(0); } let _ = E::A(D(6)); "" }), D(1), 5usize);
    show!("f2"); let _ = f2("", mk(4u8), 3usize);
    show!("f2"); let _ = f2(p("x"), pick(true, D(8), D(8)), 4usize);
    show!("f3"); let _ = f3(false, 8usize);
    show!("f3"); let _ = f3(((2usize) == (2usize)), 0usize);
    show!("f3"); let _ = f3(!true, ((3usize + 8usize) % 60));
    show!("f3"); let _ = f3((true || false), 0usize);
    show!("f4"); let _ = f4((match None::<i32> { Some(v54) => Some(8u8), None => None::<u8> }));
    show!("f4"); let _ = f4(pick(false, Some(6u8), Some(7u8)));
    show!("f4"); let _ = f4(app(|_| None::<u8>, 6u8));
    show!("f4"); let _ = f4(None::<u8>);
    show!("f5"); let _ = f5((match Some(5) { Some(v68) => 4u8, None => 4u8 }), Some(6u8));
    show!("f5"); let _ = f5(app(|_| 8u8, 3u8), (Some(7u8)).map(|v69| v69));
    show!("f5"); let _ = f5((D(3)).get(), (match E::A(D(6)) { E::A(v70) => Some(3u8), E::B(v71, v72) if v72 => Some(7u8), _ => None::<u8> }));
    show!("f5"); let _ = f5(5u8, Some(2u8));
}

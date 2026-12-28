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
fn f0(a0: P, a1: D) -> u8 {
    (((if false { let _ = P { a: D(6), b: 6, c: D(16) }; show!(7u8); 4u8 } else { 8u8 }) + 2u8) % 60)
}
fn f1(a0: D, a1: Option<D>, a2: Vec<D>) -> (i32, D) {
    let _ = pick(((4usize) < (0usize)), Some(((3u8) == (3u8))), app(|_| Some(false), 5u8));
    (0, D(4))
}
fn f2(a0: Vec<P>) -> E {
    for v3 in 0..3u8 { show!((match pick(false, Some(("yy", D(8))), None::<(&'static str, D)>) { Some(v4) => true, None => false }));
if true { break }     let mut v5: (u8, u8) = (7u8, 1u8); }
    E::B(7, true)
}
fn f3(a0: D, a1: u8) -> E {
    let v12 = |v11: u8| { for v13 in 0..3u8 { show!(((if false { (match E::A(D(6)) { E::A(v14) => 7, E::B(v15, v16) if v16 => 1, _ => 5 }) } else { 8 }) as usize));
    let v17: &'static str = once(|| p("x")); } 6usize }; let _ = v12(8u8); let _ = v12(3);
    E::B(4, false)
}
fn f4() -> Option<usize> {
    let _ = ({ if let Some(v24) = (Some(0u8)).map(|v23| pick(false, 0usize, 6usize)) { let v31: u8 = ({ let v30: Vec<u8> = ({ let mut v25: u8 = 0u8; (match E::A(D(4)) { E::A(v26) => Vec::<u8>::new(), E::B(v27, v28) if v28 => pick(false, Vec::<u8>::new(), Vec::<u8>::new()), _ => ({ let mut v29: Vec<u8> = Vec::new(); v29.push(4u8); v29 }) }) }); size(pick(true, D(5), D(0))) });
    if let Some(v62) = (match (if false { if let Some(v54) = (if (match E::B(7, true) { E::A(v32) => false, E::B(v33, v34) if v34 => v34, _ => true }) { Some(true) } else { let v36: P = ({ P { c: (Some(D(3)))?, b: ({ let v35: (D, bool) = app(|_| pick(((1u8) == v31), (D(0), true), (D(4), true)), 4u8); 7u8 }), a: D(0u8) } }); for v37 in 0..2u8 { if pick(({ let _ = Some(8); false }), (v24 < v24), (match None::<Option<i32>> { Some(v38) => true, None => true })) { show!(once(|| p("yy")));
    let mut v51: Option<usize> = (match (if app(|_| false, 1u8) { E::B(v31, true) } else { show!(({ let v39: D = mk(v31); p(((1 + 4) % 60)) })); E::B(v37, false) }) { E::A(v40) => (match (match E::A(D(0)) { E::A(v43) => E::A(D(0)), E::B(v44, v45) if v45 => E::C, _ => E::A(D(6)) }) { E::A(v46) => Some(2usize), E::B(v47, v48) if v48 => (None::<u8>).map(|v49| v24), _ => Some(7usize) }), E::B(v41, v42) if v42 => (if v42 { (match Some("") { Some(v50) => Some(2usize), None => Some(5usize) }) } else { let _ = Some(E::A(D(0))); Some(3usize) }), _ => Some(2usize) }); } else { let mut v52: E = E::B(4, false); }
    let v53: u8 = v31; } Some(true) }) { let v56 = |v55: u8| { let _ = D(6); P { a: D(5), b: 5, c: D(15) } }; let _ = v56(1u8); let _ = v56(0);
    for v57 in 0..2u8 { let mut v58: P = P { a: D(2), b: 2, c: D(12) };
if false { break }     for v59 in 0..2u8 { show!(3);
    let mut v60: D = D(5); } } } None::<(D, D)> } else { None::<(D, D)> }) { Some(v61) => Some(""), None => Some("x") }) { show!(3u8); } } if let Some(v63) = Some(P { a: D(2), b: 2, c: D(12) }) { let v65 = |v64: u8| { let mut v66: &'static str = "yy"; if false { let _ = P { a: D(0), b: 0, c: D(10) };
    let mut v67: Vec<&'static str> = Vec::<&'static str>::new(); } E::A(D(0)) }; let _ = v65(1u8); let _ = v65(7);
    let mut v68: D = D(7); } Some(P { a: D(1), b: 1, c: D(11) }) })?;
    Some(3usize)
}
fn f5(a0: bool) -> u8 {
    let _ = (P { c: D(5u8), b: ((4usize) as u8), a: (match Some(E::A(D(6))) { Some(v69) => D(3), None => D(4) }) }).a;
    3u8
}
fn main() {
    show!("f0"); let _ = f0(app(|_| P { a: D(6), b: 6, c: D(16) }, 0u8), once(|| D(5)));
    show!("f0"); let _ = f0(P { c: D(7), b: 3u8, a: D(0) }, D(7));
    show!("f0"); let _ = f0(P { c: D(0), b: 7u8, a: D(2) }, D(4));
    show!("f0"); let _ = f0(P { a: D(8), b: 8, c: D(18) }, (P { a: D(5), b: 5, c: D(15) }).c);
    show!("f1"); let _ = f1(D(4u8), None::<D>, Vec::<D>::new());
    show!("f1"); let _ = f1((match Some(D(3)) { Some(v1) => D(5), None => D(6) }), Some(D(5)), Vec::<D>::new());
    show!("f1"); let _ = f1(D(8), (if true { show!(true); Some(D(3)) } else { let v2: bool = true; Some(D(2)) }), Vec::<D>::new());
    show!("f1"); let _ = f1(pick(true, D(2), D(6)), Some(D(6)), Vec::<D>::new());
    show!("f2"); let _ = f2((match E::B(7, true) { E::A(v6) => Vec::<P>::new(), E::B(v7, v8) if v8 => Vec::<P>::new(), _ => Vec::<P>::new() }));
    show!("f2"); let _ = f2(({ let mut v9: Vec<P> = Vec::new(); v9.push(P { a: D(3), b: 3, c: D(13) }); v9 }));
    show!("f2"); let _ = f2(Vec::<P>::new());
    show!("f2"); let _ = f2(({ let mut v10: Vec<P> = Vec::new(); v10.push(P { a: D(2), b: 2, c: D(12) }); v10 }));
    show!("f3"); let _ = f3((match E::A(D(3)) { E::A(v18) => D(7), E::B(v19, v20) if v20 => D(8), _ => D(8) }), 1u8);
    show!("f3"); let _ = f3(mk(2u8), (match Some(Vec::<u8>::new()) { Some(v21) => 1u8, None => 7u8 }));
    show!("f3"); let _ = f3(D(4u8), (match None::<(bool, u8)> { Some(v22) => 2u8, None => 5u8 }));
    show!("f3"); let _ = f3(mk(1u8), pick(true, 5u8, 4u8));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(false);
    show!("f5"); let _ = f5(pick(true, true, false));
    show!("f5"); let _ = f5(once(|| true));
    show!("f5"); let _ = f5((7 < 0));
}

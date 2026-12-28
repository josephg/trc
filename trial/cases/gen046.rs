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
fn f0(a0: (u8, u8), a1: Option<D>, a2: P) -> usize {
    ((p(1)) as usize)
}
fn f1() -> E {
    let v5: u8 = (1 as u8);
    if ((if true { true } else { show!(({ let _ = Some((match (if true { if (true && false) { return pick(true, E::A(D(6)), E::B(4, false)); } let mut v23: D = ({ if false { let v7 = |v6: u8| { for v8 in 0..4u8 { let v10 = |v9: u8| { let _ = (if ((match Some(7) { Some(v11) => true, None => true }) || ((2usize) < (6usize))) { let _ = pick((if true { let mut v12: Option<P> = ({ app(|_| pick(false, None::<P>, Some(P { a: D(1), b: 1, c: D(11) })), 6u8) }); true } else { let v14: Vec<u8> = ({ let mut v13: Vec<u8> = Vec::new(); v13.push((D(1u8)).get()); v13 }); for v15 in 0..3u8 { let v16: u8 = v9;
if (7 < 1) { break }     let v17: Option<Option<P>> = Some(Some(P { a: D(7), b: 7, c: D(17) })); } true }), pick(false, Vec::<&'static str>::new(), Vec::<&'static str>::new()), Vec::<&'static str>::new()); (match E::B(7, true) { E::A(v18) => D(0), E::B(v19, v20) if v20 => D(3), _ => D(2) }) } else { show!("yy"); let mut v21: Vec<D> = Vec::<D>::new(); D(7) }); 7u8 }; let _ = v10(5u8); let _ = v10(4);
if false { continue } } let _ = D(1); (1u8, D(3)) }; let _ = v7(7u8); let _ = v7(4);
    let _ = E::A(D(0)); } let mut v22: (P, u8) = (P { a: D(1), b: 1, c: D(11) }, 3u8); D(4) }); None::<Option<D>> } else { if true { return E::A(D(6)); } Some(None::<D>) }) { Some(v24) => 7, None => 5 })); 2 })); true }) || true) { show!(1u8);
    for v25 in 0..2u8 { for v26 in 0..3u8 { let _ = E::C; } } } else { let v27: D = D(3); }
    E::B(7, true)
}
fn f2(a0: P, a1: usize) -> Option<E> {
    (if (match E::A(D(0)) { E::A(v28) => false, E::B(v29, v30) if v30 => v30, _ => false }) { let v31: i32 = 2; Some(E::A(D(6))) } else { if false { return Some(E::C); } if let Some(v32) = Some(1u8) { let mut v33: D = D(2);
    v33 = D(0); } Some(E::A(D(0))) })
}
fn f3(a0: D) -> u8 {
    let mut v36: bool = app(|_| (match Some(true) { Some(v35) => v35, None => !true }), 1u8);
    7u8
}
fn f4(a0: Vec<u8>, a1: &'static str, a2: Option<bool>) -> D {
    if true { return ({ let _ = ({ if let Some(v41) = (match E::C { E::A(v38) => None::<u8>, E::B(v39, v40) if v40 => Some(6u8), _ => Some(7u8) }).map(|v37| a1) { show!((match (match Some((D(5), 7usize)) { Some(v42) => Some((0, "yy")), None => (match E::C { E::A(v43) => None::<(i32, &'static str)>, E::B(v44, v45) if v45 => None::<(i32, &'static str)>, _ => None::<(i32, &'static str)> }) }) { Some(v46) => app(|_| 2u8, 6u8), None => 3u8 }));
    let mut v50: E = E::A((match Some(6u8) { Some(v47) => (if false { for v48 in 0..2u8 { let _ = E::B(v48, (true || (if true { let mut v49: ((usize, D), usize) = ((4usize, D(3)), 6usize); true } else { show!(v48); true }))); } D(7) } else { D(0) }), None => D(6) })); } Some("") }); D(1) }); }
    D(0)
}
fn f5(a0: P) -> usize {
    if let Some(v56) = pick(!false, ({ None::<u8> }), (match Some(false) { Some(v55) => Some(2u8), None => Some(0u8) })) { let v58 = |v57: u8| { (match E::B(v56, false) { E::A(v59) => E::A(D(0)), E::B(v60, v61) if v61 => E::A(D(1)), _ => E::B(4, false) }) }; let _ = v58(5u8); let _ = v58(5);
    let v63 = |v62: u8| { true }; let _ = v63(6u8); let _ = v63(0); }
    5usize
}
fn main() {
    show!("f0"); let _ = f0((match E::C { E::A(v1) => (8u8, 4u8), E::B(v2, v3) if v3 => (4u8, 8u8), _ => (4u8, 5u8) }), Some(D(5)), P { a: D(5), b: 5, c: D(15) });
    show!("f0"); let _ = f0((8u8, 5u8), None::<D>, P { a: D(3), b: 3, c: D(13) });
    show!("f0"); let _ = f0((match Some((E::A(D(6)), P { a: D(6), b: 6, c: D(16) })) { Some(v4) => (3u8, 1u8), None => (0u8, 3u8) }), Some(D(7)), P { a: D(5), b: 5, c: D(15) });
    show!("f0"); let _ = f0((4u8, 5u8), None::<D>, P { a: D(8), b: 8, c: D(18) });
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(({ let mut v34: E = E::C; P { a: D(6), b: 6, c: D(16) } }), 7usize);
    show!("f2"); let _ = f2(P { a: D(7), b: 7, c: D(17) }, once(|| 5usize));
    show!("f2"); let _ = f2(P { c: D(6), b: 8u8, a: D(5) }, 2usize);
    show!("f2"); let _ = f2(P { c: D(7), b: 4u8, a: D(3) }, 7usize);
    show!("f3"); let _ = f3(once(|| D(1)));
    show!("f3"); let _ = f3(once(|| D(4)));
    show!("f3"); let _ = f3(mk(7u8));
    show!("f3"); let _ = f3((if false { show!(5usize); D(7) } else { let _ = P { a: D(7), b: 7, c: D(17) }; D(6) }));
    show!("f4"); let _ = f4(({ let mut v51: Vec<u8> = Vec::new(); v51.push(1u8); v51 }), p("yy"), Some(true));
    show!("f4"); let _ = f4(({ let mut v52: Vec<u8> = Vec::new(); v52.push(4u8); v52 }), p(""), None::<bool>);
    show!("f4"); let _ = f4((match None::<Option<i32>> { Some(v53) => Vec::<u8>::new(), None => Vec::<u8>::new() }), "yy", Some(false));
    show!("f4"); let _ = f4(({ let mut v54: Vec<u8> = Vec::new(); v54.push(8u8); v54 }), p("yy"), Some(true));
    show!("f5"); let _ = f5((match E::C { E::A(v64) => P { a: D(4), b: 4, c: D(14) }, E::B(v65, v66) if v66 => P { a: D(1), b: 1, c: D(11) }, _ => P { a: D(1), b: 1, c: D(11) } }));
    show!("f5"); let _ = f5(P { c: D(1), b: 5u8, a: D(8) });
    show!("f5"); let _ = f5(P { a: D(6), b: 6, c: D(16) });
    show!("f5"); let _ = f5(({ P { a: D(0), b: 0, c: D(10) } }));
}

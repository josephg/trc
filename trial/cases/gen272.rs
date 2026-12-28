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
fn f0() -> E {
    let mut v1: u8 = p(4u8);
    let _ = Some((match pick(false, E::C, E::B(7, true)) { E::A(v2) => v2, E::B(v3, v4) if v4 => mk(2u8), _ => once(|| D(0)) }));
    let mut v5: u8 = (v1 * 0u8 % 20);
    let _ = Some(E::B(v1, true));
    if let Some(v9) = pick(pick(true, false, true), Some(None::<P>), (match E::C { E::A(v6) => Some(Some(P { a: D(5), b: 5, c: D(15) })), E::B(v7, v8) if v8 => None::<Option<P>>, _ => None::<Option<P>> })) { let v11 = |v10: u8| { once(|| pick(true, Vec::<E>::new(), Vec::<E>::new())) }; let _ = v11(0u8); let _ = v11(1);
    let mut v14: D = (if app(|_| (3 < 4), 8u8) { let mut v12: u8 = v1; D((match Some(3u8) { Some(v13) => 5u8, None => 8u8 })) } else { show!((((7usize) * 6usize % 20) == (once(|| ((0usize) * 0usize % 20))))); mk(v1) }); }
    let mut v22: Vec<&'static str> = (match once(|| (match Some(Vec::<bool>::new()) { Some(v15) => E::B(4, false), None => E::C })) { E::A(v16) => (match Some(true) { Some(v19) => Vec::<&'static str>::new(), None => Vec::<&'static str>::new() }), E::B(v17, v18) if v18 => once(|| ({ let mut v20: Vec<&'static str> = Vec::new(); v20.push("yy"); v20 })), _ => ({ let mut v21: Vec<&'static str> = Vec::new(); v21.push(p("")); v21 }) });
    for v23 in 0..3u8 { v1 = (pick(true, P { a: D(1), b: 1, c: D(11) }, P { a: D(0), b: 0, c: D(10) })).b;
    let v52: Option<u8> = (if (1 == (if true { let mut v27: (bool, i32) = (((7 * 4 % 20) == (match E::A(D(0)) { E::A(v24) => 2, E::B(v25, v26) if v26 => 8, _ => 6 })), app(|_| 8, 2u8)); 0 } else { let v29 = |v28: u8| { if (if ({ false }) { (0 < 1) } else { !false }) { let v39: P = P { c: (match app(|_| E::A(D(3)), 5u8) { E::A(v30) => ({ for v33 in 0..3u8 { let mut v34: Option<P> = Some(P { c: D(6), b: 7u8, a: D(6) });
    let mut v38: P = P { c: (match (Some(4u8)).map(|v35| (7u8, 4u8)) { Some(v36) => D(1u8), None => once(|| D(7)) }), b: (if (true || false) { once(|| 6u8) } else { v33 }), a: D((match Some("x") { Some(v37) => v23, None => 3u8 })) }; } D(0) }), E::B(v31, v32) if v32 => mk(0u8), _ => D(7u8) }), b: (Some(D(1))).more(), a: mk(v28) };
    let _ = ({ ({ let mut v40: Vec<i32> = Vec::new(); v40.push(((0usize) as i32)); v40 }) }); } else { let _ = app(|_| app(|_| P { c: D(5), b: 0u8, a: D(6) }, 5u8), 6u8); } show!((match E::A(D(v5)) { E::A(v41) => ((app(|_| 6, 7u8)) < (match Some((0u8, E::B(4, false))) { Some(v44) => 1, None => 1 })), E::B(v42, v43) if v43 => ((pick(true, 5, 2)) == ((4 + 0) % 60)), _ => app(|_| (4 < 3), 4u8) })); (((4usize) as i32) == (if true { let v46 = |v45: u8| { let mut v49: (Option<i32>, bool) = ((match (Some(6u8)).map(|v47| "x") { Some(v48) => app(|_| Some(5), 8u8), None => Some(4) }), ((pick(true, 3, 2)) == ((3 + 4) % 60))); P { a: D(5), b: 5, c: D(15) } }; let _ = v46(0u8); let _ = v46(0); 3 } else { 3 })) }; let _ = v29(2u8); let _ = v29(1); let _ = Vec::<E>::new(); 8 })) { if true { let mut v50: bool = false;
    let mut v51: u8 = 0u8; } None::<u8> } else { v22 = Vec::<&'static str>::new(); let _ = (2u8, true); None::<u8> }); }
    E::B(4, false)
}
fn f1() -> Vec<E> {
    app(|_| Vec::<E>::new(), 7u8)
}
fn f2(a0: u8, a1: &'static str) -> usize {
    (match pick(true, Some(Vec::<u8>::new()), Some(Vec::<u8>::new())) { Some(v53) => 2usize, None => 0usize })
}
fn f3(a0: u8) -> P {
    app(|_| P { c: D(5), b: 4u8, a: D(4) }, 0u8)
}
fn f4(a0: Option<E>) -> u8 {
    let v68: bool = pick(((0usize) < (app(|_| 1usize, 4u8))), (if (match Some(D(3)) { Some(v58) => false, None => false }) { let _ = ({ let mut v59: Vec<&'static str> = Vec::new(); v59.push(p("")); v59 }); let mut v66: P = P { c: (match (if true { E::C } else { if let Some(v60) = Some(8) { let v61: &'static str = ""; } for v62 in 0..2u8 { if false { break }     show!("yy"); } E::A(D(6)) }) { E::A(v63) => D(4), E::B(v64, v65) if v65 => D(0), _ => D(7) }), b: 1u8, a: D(6) }; false } else { let v67: (usize, Option<D>) = (4usize, Some(D(8))); true }), true);
    2u8
}
fn f5(a0: u8, a1: D) -> D {
    (P { a: D(7), b: 7, c: D(17) }).c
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
    show!("f2"); let _ = f2(size(D(7)), "yy");
    show!("f2"); let _ = f2((if false { 7u8 } else { let mut v54: Option<D> = None::<D>; 0u8 }), "");
    show!("f2"); let _ = f2(((5u8) * 2u8 % 20), (if false { let mut v55: P = P { a: D(4), b: 4, c: D(14) }; let mut v56: Option<&'static str> = Some(""); "yy" } else { show!(6usize); "yy" }));
    show!("f2"); let _ = f2((match None::<E> { Some(v57) => 1u8, None => 6u8 }), "");
    show!("f3"); let _ = f3((8 as u8));
    show!("f3"); let _ = f3(2u8);
    show!("f3"); let _ = f3((P { a: D(5), b: 5, c: D(15) }).b);
    show!("f3"); let _ = f3(((5u8 + 0u8) % 60));
    show!("f4"); let _ = f4((match None::<&'static str> { Some(v69) => Some(E::A(D(0))), None => Some(E::C) }));
    show!("f4"); let _ = f4(({ let v70: u8 = 4u8; Some(E::C) }));
    show!("f4"); let _ = f4((if false { let v71: bool = true; Some(E::A(D(3))) } else { Some(E::C) }));
    show!("f4"); let _ = f4(once(|| None::<E>));
    show!("f5"); let _ = f5(p(3u8), (match None::<u8> { Some(v72) => D(2), None => D(2) }));
    show!("f5"); let _ = f5((match E::C { E::A(v73) => 4u8, E::B(v74, v75) if v75 => v74, _ => 7u8 }), D(8));
    show!("f5"); let _ = f5((P { a: D(8), b: 8, c: D(18) }).b, D(2u8));
    show!("f5"); let _ = f5((P { a: D(6), b: 6, c: D(16) }).b, mk(8u8));
}

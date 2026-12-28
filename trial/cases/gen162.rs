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
fn f0(a0: usize, a1: E) -> E {
    E::A((P { a: D(0), b: 0, c: D(10) }).c)
}
fn f1() -> Option<P> {
    (if false { let v5 = |v4: u8| { 6u8 }; let _ = v5(2u8); let _ = v5(8); let v6: u8 = 0u8; None::<P> } else { for v7 in 0..3u8 { let _ = Some(D(0)); } if true { let v8: i32 = 5;
    let mut v9: D = D(1); } None::<P> })
}
fn f2() -> Option<D> {
    (Some(Some(D(3))))?
}
fn f3(a0: D) -> &'static str {
    if (if false { let mut v10: D = a0; for v11 in 0..4u8 { let _ = (Some(v11)).map(|v12| ((({ 7usize }) + (match E::B(4, false) { E::A(v13) => 2usize, E::B(v14, v15) if v15 => 7usize, _ => 1usize })) % 60));
if (6 < 3) { continue }     let mut v16: u8 = v11; } false } else { for v17 in 0..2u8 { for v18 in 0..3u8 { let _ = D(3); }
    let mut v19: Vec<D> = Vec::<D>::new(); } false }) { return "yy"; }
    "x"
}
fn f4(a0: &'static str, a1: D, a2: P) -> u8 {
    let v21: bool = ((a0.len()) < (match Some(P { a: D(8), b: 8, c: D(18) }) { Some(v20) => 1usize, None => 6usize }));
    1u8
}
fn f5(a0: u8, a1: usize) -> &'static str {
    let v24: u8 = a0;
    let mut v75: P = (if (((3 + 2) % 60) < (match E::B(1, false) { E::A(v25) => 2, E::B(v26, v27) if v27 => 2, _ => 0 })) { (match (match Some(5usize) { Some(v28) => None::<D>, None => None::<D> }) { Some(v29) => P { c: v29, b: 7u8, a: D(4) }, None => app(|_| P { a: D(1), b: 1, c: D(11) }, 7u8) }) } else { P { c: D(a0), b: (if false { let mut v74: (P, (usize, D)) = (match (Some(7u8)).map(|v30| pick(true, ("yy", "yy"), ("yy", ""))) { Some(v31) => (match pick(false, E::B(4, false), E::A(D(3))) { E::A(v32) => (P { a: D(6), b: 6, c: D(16) }, (2usize, D(6))), E::B(v33, v34) if v34 => (match None::<&'static str> { Some(v35) => (P { a: D(1), b: 1, c: D(11) }, (1usize, D(5))), None => (P { a: D(1), b: 1, c: D(11) }, (7usize, D(7))) }), _ => (if true { let mut v36: (Vec<&'static str>, P) = pick((false && true), (Vec::<&'static str>::new(), P { a: D(2), b: 2, c: D(12) }), (Vec::<&'static str>::new(), P { c: D(0), b: v24, a: D(7) })); (P { a: D(0), b: 0, c: D(10) }, (4usize, D(6))) } else { (P { a: D(6), b: 6, c: D(16) }, (3usize, D(4))) }) }), None => ({ let v38 = |v37: u8| { let mut v40: E = E::B(f4(p("yy"), (match Some(P { a: D(0), b: 0, c: D(10) }) { Some(v39) => D(4), None => D(8) }), pick(true, P { a: D(2), b: 2, c: D(12) }, P { a: D(1), b: 1, c: D(11) })), (({ true }) && (false || true))); P { c: D(3u8), b: (if false { let _ = P { c: D(v37), b: v37, a: (if pick(true, true, false) { (P { a: D(6), b: 6, c: D(16) }).c } else { mk(v37) }) }; show!((match app(|_| (match E::B(7, true) { E::A(v41) => E::C, E::B(v42, v43) if v43 => E::B(7, true), _ => E::C }), 0u8) { E::A(v44) => (({ 6 }) * 3 % 20), E::B(v45, v46) if v46 => ((6u8) as i32), _ => p(p(7)) })); 3u8 } else { for v47 in 0..3u8 { let v49 = |v48: u8| { show!((match Some(E::C) { Some(v50) => ({ let v52: Vec<u8> = ({ let mut v51: Vec<u8> = Vec::new(); v51.push(v37); v51 }); let v73: &'static str = (if pick(false, (a1 < (4usize)), once(|| true)) { p("x") } else { let mut v70: bool = !(true && ({ let mut v69: i32 = (if once(|| true) { once(|| 6) } else { let _ = app(|_| (match E::A(D(4)) { E::A(v53) => ({ let mut v56: Vec<E> = Vec::new(); v56.push(E::A(D(0))); v56 }), E::B(v54, v55) if v55 => once(|| Vec::<E>::new()), _ => (if true { if (v47 < v48) { let _ = ({ ({ let _ = (match once(|| Some(8)) { Some(v57) => once(|| (E::A(D(3)), 1)), None => (match E::A(D(0)) { E::A(v58) => (E::B(4, false), 3), E::B(v59, v60) if v60 => app(|_| (E::B(1, false), 3), 1u8), _ => (E::B(4, false), 6) }) }); pick(true, Vec::<u8>::new(), Vec::<u8>::new()) }) });
    let _ = pick((v37 == ((P { a: D(0), b: 0, c: D(10) }).b)), mk((match E::C { E::A(v61) => 5u8, E::B(v62, v63) if v63 => 1u8, _ => 7u8 })), (match E::A(D(4)) { E::A(v64) => (match Some(Vec::<D>::new()) { Some(v67) => D(2), None => D(0) }), E::B(v65, v66) if v66 => mk(v24), _ => (match Some(E::C) { Some(v68) => D(8), None => D(5) }) })); } Vec::<E>::new() } else { Vec::<E>::new() }) }), 8u8); show!(true); 4 }); let _ = (true, 4u8); true })); let v72 = |v71: u8| { 2 }; let _ = v72(2u8); let _ = v72(8); "yy" }); v73 }), None => "x" }).len()); None::<u8> }; let _ = v49(5u8); let _ = v49(1); } 7u8 }), a: D(5) } }; let _ = v38(3u8); let _ = v38(3); (P { a: D(1), b: 1, c: D(11) }, (3usize, D(2))) }) }); a0 } else { 7u8 }), a: D(1) } });
    "x"
}
fn main() {
    show!("f0"); let _ = f0(("yy").len(), E::B(2u8, false));
    show!("f0"); let _ = f0(0usize, E::A(D(0)));
    show!("f0"); let _ = f0((if true { let v2 = |v1: u8| { let mut v3: E = E::C; 8 }; let _ = v2(1u8); let _ = v2(1); 5usize } else { 1usize }), E::C);
    show!("f0"); let _ = f0(p(7usize), E::A(D(4)));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(({ D(6) }));
    show!("f3"); let _ = f3(D(2));
    show!("f3"); let _ = f3(D(4u8));
    show!("f3"); let _ = f3(once(|| D(4)));
    show!("f4"); let _ = f4((if false { let _ = (E::C, P { a: D(2), b: 2, c: D(12) }); let v22: D = D(4); "" } else { show!(""); let _ = D(6); "yy" }), D(3), P { a: D(0), b: 0, c: D(10) });
    show!("f4"); let _ = f4((match Some(Some(8u8)) { Some(v23) => "", None => "" }), D(1), P { a: D(0), b: 0, c: D(10) });
    show!("f4"); let _ = f4(p(""), (P { a: D(8), b: 8, c: D(18) }).a, P { a: D(5), b: 5, c: D(15) });
    show!("f4"); let _ = f4(pick(true, "", ""), D(1), P { a: D(5), b: 5, c: D(15) });
    show!("f5"); let _ = f5(((8u8) * 1u8 % 20), ((7usize + 6usize) % 60));
    show!("f5"); let _ = f5((match None::<usize> { Some(v76) => 4u8, None => 2u8 }), 8usize);
    show!("f5"); let _ = f5(3u8, 6usize);
    show!("f5"); let _ = f5(risk(7u8), ((4usize + 6usize) % 60));
}

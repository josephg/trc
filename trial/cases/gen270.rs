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
fn f0(a0: Vec<u8>, a1: D) -> bool {
    if (false && false) { return false; }
    let mut v13: P = (match E::A(D(1u8)) { E::A(v1) => P { c: a1, b: (if true { 0u8 } else { if (((4u8) == (8u8)) || (pick(false, false, true))) { let mut v5: Option<u8> = (Some((2 as u8))).map(|v4| (P { c: D(2), b: 1u8, a: D(4) }).b);
    if let Some(v7) = once(|| (match Some(false) { Some(v6) => Some(Some(2usize)), None => None::<Option<usize>> })) { let mut v8: Option<usize> = v7;
    let v10 = |v9: u8| { mk((match Some(P { a: D(8), b: 8, c: D(18) }) { Some(v11) => 3u8, None => 4u8 })) }; let _ = v10(8u8); let _ = v10(4); } } else {  } 3u8 }), a: mk(8u8) }, E::B(v2, v3) if v3 => P { c: mk(7u8), b: p(2u8), a: (P { a: D(6), b: 6, c: D(16) }).a }, _ => P { c: mk(2u8), b: 5u8, a: (match None::<D> { Some(v12) => v12, None => D(1) }) } });
    ((1u8) == (if true { if let Some(v14) = Some("x") { show!("x");
    let mut v15: D = D(4); } show!("yy"); 3u8 } else { let _ = None::<D>; 7u8 }))
}
fn f1(a0: (bool, D), a1: u8) -> Vec<&'static str> {
    let mut v23: u8 = size((if (5 < 6) { D(0) } else { let mut v22: &'static str = "x"; D(8) }));
    Vec::<&'static str>::new()
}
fn f2() -> Vec<P> {
    (match (Some(2u8)).map(|v24| (0u8, 5)) { Some(v25) => Vec::<P>::new(), None => Vec::<P>::new() })
}
fn f3(a0: (D, u8)) -> &'static str {
    if let Some(v27) = (Some(3u8)).map(|v26| ({ let _ = D(risk(risk(v26))); false })) { let mut v29: Option<usize> = (if v27 { None::<usize> } else { for v28 in 0..4u8 { show!("x");
    show!(6); } None::<usize> });
    let mut v30: Option<u8> = None::<u8>; }
    ""
}
fn f4(a0: Vec<E>, a1: Option<usize>) -> Option<usize> {
    for v35 in 0..3u8 { let v37: Vec<u8> = ({ let mut v36: Vec<u8> = Vec::new(); v36.push(risk(v35)); v36 });
if (if true { let v38: u8 = v35; false } else { let v40: Vec<E> = ({ let mut v39: Vec<E> = Vec::new(); v39.push(E::B(v35, once(|| true))); v39 }); false }) { break }     let _ = (match (pick(true, Some(8u8), Some(5u8))).map(|v41| ({ "x" })) { Some(v42) => once(|| (match E::A(D(3)) { E::A(v43) => D(1), E::B(v44, v45) if v45 => D(5), _ => D(5) })), None => D(2u8) }); }
    if (if (None::<bool>)? { (true && false) } else { let mut v52: E = (if true { Some(E::A(D(6))) } else { let _ = P { c: (Some(D(0)))?, b: app(|_| (match E::C { E::A(v46) => 5u8, E::B(v47, v48) if v48 => v47, _ => 3u8 }), 8u8), a: (match E::A(D(3)) { E::A(v49) => P { a: D(6), b: 6, c: D(16) }, E::B(v50, v51) if v51 => P { a: D(6), b: 6, c: D(16) }, _ => P { a: D(6), b: 6, c: D(16) } }).c }; Some(E::A(D(3))) })?; false }) { show!(4); }
    None::<usize>
}
fn f5(a0: P) -> D {
    D((D(2)).eat())
}
fn main() {
    show!("f0"); let _ = f0(({ let mut v16: Vec<u8> = Vec::new(); v16.push(0u8); v16 }), (if true { D(2) } else { D(3) }));
    show!("f0"); let _ = f0(({ let mut v17: Vec<u8> = Vec::new(); v17.push(2u8); v17 }), (match E::C { E::A(v18) => D(8), E::B(v19, v20) if v20 => D(2), _ => D(5) }));
    show!("f0"); let _ = f0(({ Vec::<u8>::new() }), (match Some((true, 7u8)) { Some(v21) => D(3), None => D(7) }));
    show!("f0"); let _ = f0(app(|_| Vec::<u8>::new(), 0u8), mk(7u8));
    show!("f1"); let _ = f1(app(|_| (true, D(3)), 2u8), app(|_| 1u8, 7u8));
    show!("f1"); let _ = f1(app(|_| (true, D(6)), 4u8), risk(0u8));
    show!("f1"); let _ = f1((false, D(2)), 7u8);
    show!("f1"); let _ = f1((false, D(7)), 5u8);
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((D(5), 1u8));
    show!("f3"); let _ = f3(({ (D(1), 5u8) }));
    show!("f3"); let _ = f3((match E::B(4, false) { E::A(v31) => (D(2), 2u8), E::B(v32, v33) if v33 => (D(8), 4u8), _ => (D(4), 5u8) }));
    show!("f3"); let _ = f3((match Some(4u8) { Some(v34) => (D(4), 3u8), None => (D(2), 7u8) }));
    show!("f4"); let _ = f4((match E::C { E::A(v53) => Vec::<E>::new(), E::B(v54, v55) if v55 => Vec::<E>::new(), _ => Vec::<E>::new() }), Some(2usize));
    show!("f4"); let _ = f4(Vec::<E>::new(), (None::<u8>).map(|v56| 8usize));
    show!("f4"); let _ = f4(({ let mut v57: Vec<E> = Vec::new(); v57.push(E::A(D(3))); v57 }), ({ show!(1u8); let v58: D = D(2); Some(5usize) }));
    show!("f4"); let _ = f4(({ let mut v59: Vec<E> = Vec::new(); v59.push(E::C); v59 }), Some(7usize));
    show!("f5"); let _ = f5(P { c: D(3), b: 4u8, a: D(1) });
    show!("f5"); let _ = f5(P { c: D(1), b: 8u8, a: D(7) });
    show!("f5"); let _ = f5(P { a: D(8), b: 8, c: D(18) });
    show!("f5"); let _ = f5(P { c: D(7), b: 7u8, a: D(3) });
}

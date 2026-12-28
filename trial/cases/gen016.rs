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
    E::A(app(|_| D(3), 8u8))
}
fn f1(a0: u8, a1: (D, P)) -> u8 {
    show!((if (match Some((D(0), D(5))) { Some(v1) => true, None => false }) { (a0 < a0) } else { (match Some("yy") { Some(v2) => false, None => true }) }));
    a0
}
fn f2() -> usize {
    let v30: &'static str = (if pick((match None::<u8> { Some(v8) => false, None => false }), (match None::<D> { Some(v9) => false, None => false }), ((0usize) < (6usize))) { let _ = (match Some(pick(true, 4, 5)) { Some(v10) => (P { c: D(1), b: 6u8, a: D(4) }, (match E::B(7, true) { E::A(v11) => 4, E::B(v12, v13) if v13 => v10, _ => v10 })), None => (pick(true, P { a: D(5), b: 5, c: D(15) }, P { a: D(3), b: 3, c: D(13) }), (match Some(Some(4usize)) { Some(v14) => 1, None => 0 })) }); p("yy") } else { for v15 in 0..3u8 { let _ = Some(D(((8u8 + v15) % 60)));
if (match E::A(D(3)) { E::A(v16) => true, E::B(v17, v18) if v18 => v18, _ => false }) { continue }     if let Some(v19) = None::<i32> { for v20 in 0..3u8 { let v21: &'static str = "x";
if false { break }     if false { for v22 in 0..3u8 { if true { let mut v23: usize = 2usize;
    show!(v19); }
    if let Some(v24) = Some(P { a: D(5), b: 5, c: D(15) }) { let _ = P { a: D(8), b: 8, c: D(18) };
    let v26 = |v25: u8| { None::<u8> }; let _ = v26(3u8); let _ = v26(4); } }
    for v27 in 0..2u8 { let _ = D(8);
if false { break } } } else { let mut v28: u8 = v20; } }
    let mut v29: Vec<D> = Vec::<D>::new(); } } "" });
    3usize
}
fn f3(a0: u8, a1: bool, a2: u8) -> &'static str {
    let v32 = |v31: u8| { let _ = ((match f0() { E::A(v33) => mk(7u8), E::B(v34, v35) if v35 => mk(v34), _ => pick(a1, D(1), D(8)) }), ({ let _ = ({ let mut v36: Vec<usize> = Vec::new(); v36.push(({ ((4usize + 4usize) % 60) })); v36 }); (7 * 0 % 20) })); (P { a: D(2), b: 2, c: D(12) }, D(7)) }; let _ = v32(2u8); let _ = v32(6);
    if a1 { return ({ let v41: (Vec<D>, (bool, D)) = (match Some((false, D(1))) { Some(v37) => (Vec::<D>::new(), (true, D(5))), None => (match E::B(7, true) { E::A(v38) => (Vec::<D>::new(), (true, D(1))), E::B(v39, v40) if v40 => (Vec::<D>::new(), (true, D(0))), _ => (Vec::<D>::new(), (false, D(4))) }) }); let _ = D(a2); "yy" }); }
    for v42 in 0..2u8 { if (match Some(P { a: D(4), b: 4, c: D(14) }) { Some(v43) => false, None => false }) { break }     if let Some(v45) = (Some(a0)).map(|v44| 8u8) {  } }
    "x"
}
fn f4(a0: E) -> Vec<E> {
    let v47: Vec<D> = ({ once(|| app(|_| Vec::<D>::new(), 1u8)) });
    for v48 in 0..3u8 { let _ = (match E::B(4, false) { E::A(v49) => Some(D(6)), E::B(v50, v51) if v51 => Some(D(1)), _ => Some(D(7)) });
if (match E::C { E::A(v52) => true, E::B(v53, v54) if v54 => v54, _ => true }) { continue }     show!(true); }
    Vec::<E>::new()
}
fn f5(a0: D, a1: i32, a2: u8) -> (usize, P) {
    app(|_| once(|| (4usize, P { a: D(8), b: 8, c: D(18) })), 5u8)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((D(8)).eat(), app(|_| (D(7), P { a: D(5), b: 5, c: D(15) }), 4u8));
    show!("f1"); let _ = f1(((7usize) as u8), (match E::B(4, false) { E::A(v3) => (D(0), P { a: D(1), b: 1, c: D(11) }), E::B(v4, v5) if v5 => (D(6), P { a: D(4), b: 4, c: D(14) }), _ => (D(3), P { a: D(4), b: 4, c: D(14) }) }));
    show!("f1"); let _ = f1(app(|_| 2u8, 5u8), (D(7), P { a: D(6), b: 6, c: D(16) }));
    show!("f1"); let _ = f1(({ let v6: (D, u8) = (D(6), 4u8); let v7: u8 = 5u8; v7 }), (D(0), P { a: D(7), b: 7, c: D(17) }));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(risk(0u8), (2 == 8), 2u8);
    show!("f3"); let _ = f3(((5usize) as u8), !true, 2u8);
    show!("f3"); let _ = f3(pick(false, 2u8, 0u8), false, 3u8);
    show!("f3"); let _ = f3(({ let mut v46: Vec<Option<E>> = Vec::<Option<E>>::new(); show!(6u8); 2u8 }), true, 6u8);
    show!("f4"); let _ = f4(({ let _ = E::A(D(6)); E::C }));
    show!("f4"); let _ = f4(f0());
    show!("f4"); let _ = f4((match Some(Vec::<&'static str>::new()) { Some(v55) => E::B(4, false), None => E::C }));
    show!("f4"); let _ = f4((match Some(2u8) { Some(v56) => E::A(D(0)), None => E::B(4, false) }));
    show!("f5"); let _ = f5(({ let v57: u8 = 4u8; let _ = D(4); D(7) }), 4, 8u8);
    show!("f5"); let _ = f5(D(3u8), (if false { 4 } else { let mut v58: &'static str = "x"; 4 }), 8u8);
    show!("f5"); let _ = f5((P { a: D(8), b: 8, c: D(18) }).c, ((4 + 8) % 60), 3u8);
    show!("f5"); let _ = f5(mk(0u8), ((5usize) as i32), 2u8);
}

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
fn f0(a0: Option<u8>, a1: bool) -> usize {
    if pick(false, true, true) { return p(2usize); }
    (match E::A(D(3)) { E::A(v1) => 6usize, E::B(v2, v3) if v3 => 3usize, _ => 5usize })
}
fn f1() -> Option<u8> {
    if (match pick(false, None::<&'static str>, Some("")) { Some(v9) => (if true { let mut v13: P = app(|_| (match E::A(D(7)) { E::A(v10) => P { a: D(1), b: 1, c: D(11) }, E::B(v11, v12) if v12 => P { a: D(5), b: 5, c: D(15) }, _ => P { c: D(2), b: 2u8, a: D(1) } }), 4u8); true } else { true }), None => false }) { show!((((pick(true, P { a: D(0), b: 0, c: D(10) }, P { a: D(7), b: 7, c: D(17) })).b + ((({ if let Some(v14) = pick(((3usize) < (4usize)), pick(false, None::<P>, Some(P { a: D(1), b: 1, c: D(11) })), Some(P { a: D(3), b: 3, c: D(13) })) { let _ = v14;
    let mut v38: E = (if once(|| true) { (if (true && true) { let mut v15: ((usize, u8), usize) = (if ((5u8) < (7u8)) { ({ ((2usize, 2u8), 0usize) }) } else { (None::<((usize, u8), usize)>)? }); E::A(D(0)) } else { for v16 in 0..4u8 { if let Some(v22) = ({ let _ = (match E::B(p(6u8), pick(true, false, true)) { E::A(v17) => v17, E::B(v18, v19) if v19 => (if (v19 && false) { (match Some((D(8), true)) { Some(v20) => D(0), None => D(6) }) } else { let v21: usize = (if (v19 || v19) { 5usize } else { pick(pick(v19, v19, v19), ((0usize + 7usize) % 60), pick(v19, 3usize, 6usize)) }); app(|_| D(3), 8u8) }), _ => D((D(7)).eat()) }); Some(3u8) }) { for v23 in 0..4u8 { if pick(true, true, true) { continue }     let mut v24: P = P { c: mk(v23), b: v16, a: app(|_| mk(v23), 5u8) }; } }
    for v25 in 0..3u8 { if let Some(v28) = Some(({ if pick((1 == 0), false, ((5usize) < (1usize))) { let v26: u8 = v16;
    if let Some(v27) = Some(E::B(8u8, false)) { show!(1u8); } } E::B(4, false) })) {  }
    let _ = Some((P { a: D(5), b: 5, c: D(15) }).c); } } E::B(1u8, true) }) } else { let mut v29: i32 = (((Some(3u8))?) as i32); let _ = Some((if !true { ({ let mut v36: u8 = pick((match E::A(D(3)) { E::A(v30) => false, E::B(v31, v32) if v32 => v32, _ => true }), ({ (match E::B(7, true) { E::A(v33) => 6u8, E::B(v34, v35) if v35 => v34, _ => 5u8 }) }), (P { c: D(8), b: 4u8, a: D(0) }).b); 1u8 }) } else { let v37: i32 = v29; 0u8 })); E::A(D(3)) }); } let _ = E::B(4, false); 2u8 }) + 1u8) % 60)) % 60));
    if true { return None::<u8>; } } else { let mut v39: E = E::A(D(0)); }
    Some(7u8)
}
fn f2(a0: P, a1: u8) -> (&'static str, &'static str) {
    let v41 = |v40: u8| { ({ let mut v42: Vec<u8> = Vec::new(); v42.push(0u8); v42 }) }; let _ = v41(4u8); let _ = v41(7);
    ("x", "x")
}
fn f3(a0: Option<usize>, a1: (i32, D), a2: P) -> Option<u8> {
    (match None::<(&'static str, P)> { Some(v44) => Some(4u8), None => Some(5u8) }).map(|v43| 4u8)
}
fn f4() -> P {
    let _ = D((P { c: D(7), b: 1u8, a: D(7) }).b);
    P { a: D(1), b: 1, c: D(11) }
}
fn f5(a0: D, a1: (i32, u8), a2: bool) -> E {
    E::A((if true { let _ = Vec::<usize>::new(); a0 } else { D(7) }))
}
fn main() {
    show!("f0"); let _ = f0(Some(5u8), (match E::A(D(6)) { E::A(v4) => true, E::B(v5, v6) if v6 => true, _ => false }));
    show!("f0"); let _ = f0((Some(4u8)).map(|v7| 6u8), true);
    show!("f0"); let _ = f0(Some(8u8), false);
    show!("f0"); let _ = f0((Some(0u8)).map(|v8| v8), true);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(P { a: D(1), b: 1, c: D(11) }, risk(7u8));
    show!("f2"); let _ = f2(P { c: D(1), b: 6u8, a: D(2) }, 3u8);
    show!("f2"); let _ = f2(P { c: D(0), b: 5u8, a: D(4) }, 6u8);
    show!("f2"); let _ = f2(once(|| P { a: D(0), b: 0, c: D(10) }), ((7u8) * 3u8 % 20));
    show!("f3"); let _ = f3(({ show!(3u8); Some(3usize) }), (1, D(0)), P { a: D(7), b: 7, c: D(17) });
    show!("f3"); let _ = f3(Some(2usize), (3, D(8)), P { a: D(4), b: 4, c: D(14) });
    show!("f3"); let _ = f3(({ Some(0usize) }), (if false { show!(true); (1, D(1)) } else { let mut v45: i32 = 3; (0, D(5)) }), P { a: D(6), b: 6, c: D(16) });
    show!("f3"); let _ = f3(Some(8usize), (3, D(4)), P { a: D(3), b: 3, c: D(13) });
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(mk(6u8), (8, 6u8), true);
    show!("f5"); let _ = f5((match E::B(4, false) { E::A(v46) => D(4), E::B(v47, v48) if v48 => D(5), _ => D(7) }), (2, 5u8), false);
    show!("f5"); let _ = f5(mk(8u8), (8, 0u8), false);
    show!("f5"); let _ = f5(mk(1u8), (3, 8u8), false);
}

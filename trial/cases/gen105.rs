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
fn f0(a0: Option<i32>) -> u8 {
    (P { c: D(7), b: 8u8, a: D(5) }).b
}
fn f1(a0: D, a1: i32, a2: Vec<E>) -> u8 {
    let mut v12: D = D(app(|_| (if false { if ((pick(false, false, true)) || (!true)) { let mut v11: D = ({ (match (match E::C { E::A(v5) => E::C, E::B(v6, v7) if v7 => E::B(7, true), _ => E::C }) { E::A(v8) => D(7u8), E::B(v9, v10) if v10 => mk(1u8), _ => (P { a: D(0), b: 0, c: D(10) }).a }) }); } 7u8 } else { 6u8 }), 8u8));
    show!((match (match E::A(D(5)) { E::A(v13) => (if true { for v16 in 0..4u8 { let _ = P { c: D(5), b: 3u8, a: D(5) };
    let _ = ({ let mut v17: Vec<u8> = Vec::new(); v17.push((if (7 == 6) { let mut v19: u8 = (match Some(once(|| false)) { Some(v18) => v16, None => (P { c: D(6), b: 3u8, a: D(0) }).b }); pick(true, 8u8, 5u8) } else { let _ = P { c: (if (true && false) { pick(false, D(7), D(4)) } else { if ((3usize) < (a2.len())) { let mut v21: Vec<D> = ({ let mut v20: Vec<D> = Vec::new(); v20.push(pick(({ show!(app(|_| true, 5u8)); v12 = D((P { a: D(7), b: 7, c: D(17) }).b); true }), mk(6u8), (P { a: D(0), b: 0, c: D(10) }).c)); v20 });
    let v23: E = (match once(|| once(|| Some(""))) { Some(v22) => E::A(D(0u8)), None => (if ({ true }) { E::A(D(4)) } else { E::B(6u8, false) }) }); } if (if true { true } else { true }) { let mut v24: usize = 3usize;
    let v25: (D, (P, E)) = (D(1), (P { a: D(0), b: 0, c: D(10) }, E::C)); } else {  } D(1) }), b: 1u8, a: D(2) }; v16 })); v17 }); } E::B(7, true) } else { show!(false); if true { return 1u8; } E::B(7, true) }), E::B(v14, v15) if v15 => E::B(1, false), _ => E::C }) { E::A(v26) => 2u8, E::B(v27, v28) if v28 => 7u8, _ => 7u8 }));
    0u8
}
fn f2() -> P {
    for v29 in 0..3u8 { let v30: u8 = v29;
if pick(true, true, false) { continue }     for v31 in 0..4u8 { let _ = (match Some((v29, P { a: D(6), b: 6, c: D(16) })) { Some(v32) => P { c: (match Some(3usize) { Some(v33) => D(5), None => D(6) }), b: 1u8, a: D(4) }, None => P { a: D(4), b: 4, c: D(14) } });
    let v34: E = E::A(D(0)); } }
    P { a: D(6), b: 6, c: D(16) }
}
fn f3(a0: Option<P>, a1: Option<D>) -> E {
    once(|| E::A(D(0)))
}
fn f4(a0: Vec<u8>) -> usize {
    let mut v47: D = pick(pick(pick(true, true, true), ({ let v41 = |v40: u8| { let _ = (if (((3 + 5) % 60) < ((1 + 2) % 60)) { for v42 in 0..3u8 { for v43 in 0..2u8 { if true { show!(v43);
    let mut v44: D = D(2); }
    let v45: usize = 2usize; } } D(0) } else { let v46: D = D(8); let _ = E::B(1, false); D(6) }); let _ = Vec::<usize>::new(); 4usize }; let _ = v41(3u8); let _ = v41(0); true }), false), D(2), D(6));
    8usize
}
fn f5() -> u8 {
    (match E::B(7u8, true) { E::A(v51) => 6u8, E::B(v52, v53) if v53 => 7u8, _ => 6u8 })
}
fn main() {
    show!("f0"); let _ = f0((Some(8u8)).map(|v1| 3));
    show!("f0"); let _ = f0((if true { let mut v2: bool = false; show!(5u8); Some(3) } else { let v3: u8 = 5u8; let v4: D = D(1); Some(7) }));
    show!("f0"); let _ = f0(once(|| Some(8)));
    show!("f0"); let _ = f0(Some(8));
    show!("f1"); let _ = f1(D(4u8), 3, Vec::<E>::new());
    show!("f1"); let _ = f1(mk(3u8), 5, Vec::<E>::new());
    show!("f1"); let _ = f1(pick(false, D(5), D(8)), 1, Vec::<E>::new());
    show!("f1"); let _ = f1(app(|_| D(0), 7u8), p(0), Vec::<E>::new());
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((match E::B(4, false) { E::A(v35) => Some(P { a: D(4), b: 4, c: D(14) }), E::B(v36, v37) if v37 => Some(P { a: D(1), b: 1, c: D(11) }), _ => Some(P { a: D(3), b: 3, c: D(13) }) }), Some(D(5)));
    show!("f3"); let _ = f3(Some(P { a: D(1), b: 1, c: D(11) }), ({ let v39 = |v38: u8| { 5usize }; let _ = v39(6u8); let _ = v39(0); Some(D(8)) }));
    show!("f3"); let _ = f3(Some(P { a: D(2), b: 2, c: D(12) }), Some(D(8)));
    show!("f3"); let _ = f3(Some(P { a: D(1), b: 1, c: D(11) }), Some(D(0)));
    show!("f4"); let _ = f4(({ let mut v48: Vec<u8> = Vec::new(); v48.push(4u8); v48 }));
    show!("f4"); let _ = f4(({ let mut v49: Vec<u8> = Vec::new(); v49.push(6u8); v49 }));
    show!("f4"); let _ = f4(Vec::<u8>::new());
    show!("f4"); let _ = f4(({ let mut v50: Vec<u8> = Vec::new(); v50.push(6u8); v50 }));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

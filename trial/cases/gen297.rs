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
fn f0(a0: D) -> E {
    let v22: E = (match pick(true, ({ if let Some(v1) = Some(pick(false, D(3), a0)) { let _ = Some(v1);
    if let Some(v7) = (match E::A(D(1)) { E::A(v2) => (match Some(D(2)) { Some(v5) => Some(Some(false)), None => None::<Option<bool>> }), E::B(v3, v4) if v4 => Some(None::<bool>), _ => (None::<u8>).map(|v6| Some(false)) }) { if let Some(v17) = (match (match Some(8u8) { Some(v8) => E::C, None => E::B(1, false) }) { E::A(v9) => once(|| None::<i32>), E::B(v10, v11) if v11 => (Some(8u8)).map(|v12| 2), _ => (if true { let mut v13: u8 = (D((P { a: D(4), b: 4, c: D(14) }).b)).eat(); let v16: i32 = (match ({ let mut v14: D = mk(v13); v14 = D(4); None::<usize> }) { Some(v15) => 6, None => 7 }); None::<i32> } else { Some(6) }) }) { for v18 in 0..2u8 { show!(false);
    show!(6usize); } } } } E::B(4, false) }), E::A(D(3))) { E::A(v19) => E::C, E::B(v20, v21) if v21 => E::C, _ => E::B(4, false) });
    E::A(D(6))
}
fn f1(a0: i32, a1: D) -> D {
    for v26 in 0..2u8 { let mut v32: usize = (match pick(false, Some(true), Some(false)) { Some(v27) => ({ if let Some(v29) = once(|| (Some(8u8)).map(|v28| "")) { let mut v30: Option<(P, P)> = Some(app(|_| (P { a: D(2), b: 2, c: D(12) }, P { a: D(2), b: 2, c: D(12) }), 2u8));
    let v31: &'static str = ""; } 7usize }), None => 4usize });
if false { continue }     if let Some(v33) = None::<(bool, D)> { if let Some(v34) = Some(4) { let mut v35: E = E::C;
    let _ = D(6); }
    let v36: (bool, E) = (false, E::A(D(3))); } }
    D(0)
}
fn f2(a0: D) -> i32 {
    ((4 + (3 * 5 % 20)) % 60)
}
fn f3(a0: u8, a1: u8) -> i32 {
    f2(D(1u8))
}
fn f4(a0: bool) -> Vec<D> {
    ({ let mut v44: Vec<D> = Vec::new(); v44.push(app(|_| D(1), 2u8)); v44 })
}
fn f5(a0: (P, D), a1: (usize, u8)) -> bool {
    let mut v51: ((u8, i32), Option<u8>) = (app(|_| (8u8, 5), 3u8), (if (true || false) { let mut v45: D = D(6); if let Some(v46) = Some(8usize) { let mut v47: Vec<(bool, D)> = Vec::<(bool, D)>::new();
    if false { return true; } } None::<u8> } else { for v48 in 0..2u8 { let _ = D(0);
if true { break }     let _ = (true, D(6)); } for v49 in 0..3u8 { let mut v50: i32 = 1;
    v50 = 8; } None::<u8> }));
    true
}
fn main() {
    show!("f0"); let _ = f0(app(|_| D(4), 5u8));
    show!("f0"); let _ = f0(D(8u8));
    show!("f0"); let _ = f0((match E::B(7, true) { E::A(v23) => D(8), E::B(v24, v25) if v25 => D(4), _ => D(1) }));
    show!("f0"); let _ = f0(pick(true, D(1), D(7)));
    show!("f1"); let _ = f1(6, (P { a: D(5), b: 5, c: D(15) }).c);
    show!("f1"); let _ = f1(4, (match E::C { E::A(v37) => D(0), E::B(v38, v39) if v39 => D(5), _ => D(7) }));
    show!("f1"); let _ = f1(pick(true, 7, 8), D(5));
    show!("f1"); let _ = f1(once(|| 6), app(|_| D(2), 0u8));
    show!("f2"); let _ = f2(mk(1u8));
    show!("f2"); let _ = f2((P { a: D(6), b: 6, c: D(16) }).c);
    show!("f2"); let _ = f2(mk(5u8));
    show!("f2"); let _ = f2(once(|| D(2)));
    show!("f3"); let _ = f3((P { a: D(3), b: 3, c: D(13) }).b, ((7u8 + 8u8) % 60));
    show!("f3"); let _ = f3((P { a: D(3), b: 3, c: D(13) }).b, risk(8u8));
    show!("f3"); let _ = f3(3u8, (match E::B(7, true) { E::A(v40) => 4u8, E::B(v41, v42) if v42 => v41, _ => 1u8 }));
    show!("f3"); let _ = f3(4u8, ({ for v43 in 0..4u8 { show!(v43);
    let _ = None::<u8>; } 6u8 }));
    show!("f4"); let _ = f4(true);
    show!("f4"); let _ = f4(true);
    show!("f4"); let _ = f4((0 < 0));
    show!("f4"); let _ = f4(pick(false, true, true));
    show!("f5"); let _ = f5((P { a: D(6), b: 6, c: D(16) }, D(7)), (0usize, 2u8));
    show!("f5"); let _ = f5((P { a: D(1), b: 1, c: D(11) }, D(8)), (2usize, 2u8));
    show!("f5"); let _ = f5((match E::A(D(3)) { E::A(v52) => (P { a: D(0), b: 0, c: D(10) }, D(8)), E::B(v53, v54) if v54 => (P { a: D(5), b: 5, c: D(15) }, D(2)), _ => (P { a: D(3), b: 3, c: D(13) }, D(8)) }), (7usize, 8u8));
    show!("f5"); let _ = f5((P { a: D(3), b: 3, c: D(13) }, D(7)), (4usize, 2u8));
}

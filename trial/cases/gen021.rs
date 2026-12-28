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
fn f0(a0: D, a1: P) -> usize {
    let _ = a0;
    show!((p("x")).len());
    let _ = pick(pick((if true { false } else { let v2 = |v1: u8| { for v3 in 0..2u8 { let v4: P = P { c: pick((v3 < v3), mk(v1), D(v3)), b: v1, a: D(v1) };
if ((6usize) < (0usize)) { break }     let v6 = |v5: u8| { E::A(D(6)) }; let _ = v6(8u8); let _ = v6(1); } let v7: u8 = v1; E::B(7, true) }; let _ = v2(2u8); let _ = v2(6); let v9 = |v8: u8| { "yy" }; let _ = v9(8u8); let _ = v9(1); false }), true, true), E::B(7, true), E::C);
    4usize
}
fn f1(a0: (D, usize), a1: i32) -> (P, i32) {
    for v12 in 0..4u8 { if (((4u8) < (3u8)) && ((4usize) == (3usize))) { let v14 = |v13: u8| { let mut v15: D = D(5); Vec::<u8>::new() }; let _ = v14(2u8); let _ = v14(5);
    if true { let mut v16: u8 = 2u8;
    let v17: &'static str = "yy"; } else { show!(5u8); } } else { for v18 in 0..2u8 { if let Some(v19) = None::<(bool, D)> { let _ = E::B(7, true);
    let _ = Some(D(0)); } } }
    show!(5u8); }
    (P { a: D(3), b: 3, c: D(13) }, 8)
}
fn f2(a0: Vec<D>, a1: u8, a2: D) -> i32 {
    for v21 in 0..3u8 { for v22 in 0..3u8 { if true { let v23: i32 = 1;
    let v24: u8 = v21; } else { let _ = ("yy", 5u8); }
    show!(7usize); }
    for v25 in 0..3u8 { let v26: u8 = 7u8; } }
    2
}
fn f3(a0: Option<P>, a1: Option<u8>, a2: usize) -> P {
    let mut v31: usize = (match Some((P { a: D(6), b: 6, c: D(16) }).b) { Some(v30) => a2, None => ((7usize + 1usize) % 60) });
    let mut v32: u8 = once(|| ((app(|_| 5u8, 0u8) + (P { a: D(8), b: 8, c: D(18) }).b) % 60));
    let _ = (E::A(D(0)), (match Some(1u8) { Some(v33) => v33, None => size(D(7)) }));
    for v34 in 0..4u8 { let v36 = |v35: u8| { show!(v35); ((match E::A(D(3)) { E::A(v37) => "yy", E::B(v38, v39) if v39 => "", _ => "x" }), E::A(D(5))) }; let _ = v36(1u8); let _ = v36(2);
if true { break }     let _ = (match E::B(v34, (5 == 8)) { E::A(v40) => ({ let v44 = |v43: u8| { let _ = mk(v34); (if !false { pick(true, 1, 8) } else { let _ = D(6); 4 }) }; let _ = v44(3u8); let _ = v44(5); (5u8, E::A(D(3))) }), E::B(v41, v42) if v42 => (6u8, E::C), _ => (1u8, E::A(D(3))) }); }
    P { a: D(6), b: 6, c: D(16) }
}
fn f4(a0: bool) -> i32 {
    show!(p(""));
    let mut v52: usize = (((match None::<bool> { Some(v51) => 3usize, None => 6usize }) + 6usize) % 60);
    8
}
fn f5(a0: Option<D>) -> Vec<usize> {
    let _ = D((match E::B(2u8, false) { E::A(v58) => 6u8, E::B(v59, v60) if v60 => v59, _ => ((2u8 + 0u8) % 60) }));
    let v62 = |v61: u8| { for v63 in 0..3u8 { show!("x");
if false { continue }     let v64: u8 = v63; } true }; let _ = v62(7u8); let _ = v62(3);
    Vec::<usize>::new()
}
fn main() {
    show!("f0"); let _ = f0((match Some(D(1)) { Some(v10) => D(7), None => D(1) }), P { a: D(7), b: 7, c: D(17) });
    show!("f0"); let _ = f0((match Some(2usize) { Some(v11) => D(0), None => D(3) }), P { a: D(4), b: 4, c: D(14) });
    show!("f0"); let _ = f0(mk(6u8), P { a: D(4), b: 4, c: D(14) });
    show!("f0"); let _ = f0(mk(6u8), app(|_| P { a: D(2), b: 2, c: D(12) }, 2u8));
    show!("f1"); let _ = f1((D(6), 8usize), 0);
    show!("f1"); let _ = f1(once(|| (D(8), 3usize)), pick(true, 3, 4));
    show!("f1"); let _ = f1((match Some(8u8) { Some(v20) => (D(7), 5usize), None => (D(7), 8usize) }), 3);
    show!("f1"); let _ = f1(({ let _ = None::<i32>; let _ = P { a: D(1), b: 1, c: D(11) }; (D(5), 7usize) }), 4);
    show!("f2"); let _ = f2((if true { if true { let v27: E = E::C;
    let mut v28: D = D(5); } Vec::<D>::new() } else { Vec::<D>::new() }), 5u8, D(2));
    show!("f2"); let _ = f2(({ let mut v29: Vec<D> = Vec::new(); v29.push(D(8)); v29 }), risk(3u8), D(8));
    show!("f2"); let _ = f2(Vec::<D>::new(), ((6usize) as u8), D(5));
    show!("f2"); let _ = f2(app(|_| Vec::<D>::new(), 6u8), 8u8, D(5));
    show!("f3"); let _ = f3((match E::A(D(3)) { E::A(v45) => Some(P { a: D(6), b: 6, c: D(16) }), E::B(v46, v47) if v47 => Some(P { a: D(0), b: 0, c: D(10) }), _ => Some(P { a: D(4), b: 4, c: D(14) }) }), Some(1u8), 0usize);
    show!("f3"); let _ = f3(Some(P { a: D(8), b: 8, c: D(18) }), (match Some(8usize) { Some(v48) => Some(3u8), None => Some(0u8) }), 8usize);
    show!("f3"); let _ = f3(Some(P { a: D(0), b: 0, c: D(10) }), (match None::<usize> { Some(v49) => Some(7u8), None => None::<u8> }), 1usize);
    show!("f3"); let _ = f3(({ let mut v50: (Option<bool>, (D, u8)) = (None::<bool>, (D(3), 1u8)); show!(7u8); Some(P { a: D(6), b: 6, c: D(16) }) }), Some(8u8), 1usize);
    show!("f4"); let _ = f4((4 == 3));
    show!("f4"); let _ = f4((if false { true } else { for v53 in 0..4u8 { let mut v54: D = D(2);
    let _ = (true, true); } false }));
    show!("f4"); let _ = f4(true);
    show!("f4"); let _ = f4((match E::B(4, false) { E::A(v55) => true, E::B(v56, v57) if v57 => v57, _ => true }));
    show!("f5"); let _ = f5(Some(D(7)));
    show!("f5"); let _ = f5(({ let v66 = |v65: u8| { let _ = P { a: D(2), b: 2, c: D(12) }; let mut v67: D = D(7); Some(E::A(D(0))) }; let _ = v66(1u8); let _ = v66(8); show!(7u8); Some(D(6)) }));
    show!("f5"); let _ = f5(Some(D(3)));
    show!("f5"); let _ = f5(Some(D(6)));
}

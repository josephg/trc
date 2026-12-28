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
fn f0(a0: P, a1: usize, a2: u8) -> D {
    let v17: usize = (if (if (match None::<i32> { Some(v1) => true, None => true }) { (match Some(8usize) { Some(v2) => false, None => true }) } else { ((0u8) < (2u8)) }) { (match E::A(D(2)) { E::A(v3) => (match E::B(4, false) { E::A(v6) => a1, E::B(v7, v8) if v8 => 5usize, _ => 4usize }), E::B(v4, v5) if v5 => ((1usize + 7usize) % 60), _ => a1 }) } else { let mut v9: D = mk(a2); (if (a1 < a1) { let v11 = |v10: u8| { Some((match Some(false) { Some(v12) => P { a: D(7), b: 7, c: D(17) }, None => P { a: D(5), b: 5, c: D(15) } })) }; let _ = v11(0u8); let _ = v11(1); let mut v13: Vec<Vec<usize>> = pick((false && false), Vec::<Vec<usize>>::new(), Vec::<Vec<usize>>::new()); 4usize } else { if let Some(v14) = Some(Some(E::C)) { if let Some(v15) = Some(D(5)) { let _ = (D(6), 2);
    let _ = E::A(D(6)); }
    for v16 in 0..3u8 { show!("yy");
if true { break }     show!(5usize); } } v9 = D(7); 7usize }) });
    D(7)
}
fn f1() -> &'static str {
    let _ = once(|| P { c: ({ let _ = E::A((if (match E::B(1, false) { E::A(v19) => true, E::B(v20, v21) if v21 => true, _ => true }) { let _ = E::A(({ let v23 = |v22: u8| { (P { c: D(5), b: v22, a: D(6) }).a }; let _ = v23(0u8); let _ = v23(2); pick(true, D(1), D(4)) })); pick(false, D(7), D(7)) } else { let v24: &'static str = ""; D(8) })); let mut v25: (Option<&'static str>, u8) = (None::<&'static str>, 8u8); D(8) }), b: 1u8, a: D(4) });
    "yy"
}
fn f2(a0: D, a1: Option<u8>, a2: u8) -> P {
    let v27: Vec<D> = ({ let mut v26: Vec<D> = Vec::new(); v26.push(f0(P { c: a0, b: 7u8, a: D(2) }, app(|_| 2usize, 0u8), a2)); v26 });
    let v29 = |v28: u8| { (match E::B(a2, true) { E::A(v30) => (if false { a1 } else { Some(3u8) }), E::B(v31, v32) if v32 => a1, _ => a1 }) }; let _ = v29(4u8); let _ = v29(1);
    P { a: D(4), b: 4, c: D(14) }
}
fn f3() -> Vec<bool> {
    ({ let mut v37: Vec<bool> = Vec::new(); v37.push((false && false)); v37 })
}
fn f4(a0: u8) -> (D, D) {
    (match (match Some("") { Some(v38) => Some(Vec::<u8>::new()), None => Some(Vec::<u8>::new()) }) { Some(v39) => (D(2), D(8)), None => (D(6), D(7)) })
}
fn f5(a0: u8, a1: Option<D>, a2: (bool, D)) -> u8 {
    let v44 = |v43: u8| { let v46: Option<&'static str> = (match (if (v43 < (5u8)) { let _ = Vec::<usize>::new(); Some(Vec::<bool>::new()) } else { None::<Vec<bool>> }) { Some(v45) => Some("x"), None => Some("") }); show!(7); D(2) }; let _ = v44(7u8); let _ = v44(5);
    a0
}
fn main() {
    show!("f0"); let _ = f0(P { c: D(0), b: 6u8, a: D(0) }, 7usize, 0u8);
    show!("f0"); let _ = f0((match Some(None::<E>) { Some(v18) => P { a: D(4), b: 4, c: D(14) }, None => P { a: D(7), b: 7, c: D(17) } }), 0usize, 3u8);
    show!("f0"); let _ = f0(P { c: D(5), b: 7u8, a: D(6) }, 8usize, 5u8);
    show!("f0"); let _ = f0((if false { P { a: D(5), b: 5, c: D(15) } } else { P { a: D(3), b: 3, c: D(13) } }), 0usize, 1u8);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(D(1u8), Some(8u8), 5u8);
    show!("f2"); let _ = f2(mk(4u8), (match E::B(7, true) { E::A(v33) => Some(7u8), E::B(v34, v35) if v35 => None::<u8>, _ => Some(0u8) }), 8u8);
    show!("f2"); let _ = f2(pick(true, D(3), D(4)), None::<u8>, 3u8);
    show!("f2"); let _ = f2(D(6u8), (None::<u8>).map(|v36| 4u8), 2u8);
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(({ let _ = D(3); let mut v40: usize = 0usize; 1u8 }));
    show!("f4"); let _ = f4(5u8);
    show!("f4"); let _ = f4((match Some(6usize) { Some(v41) => 2u8, None => 8u8 }));
    show!("f4"); let _ = f4(({ let mut v42: usize = 0usize; show!(3); 0u8 }));
    show!("f5"); let _ = f5(pick(false, 3u8, 7u8), Some(D(4)), (true, D(4)));
    show!("f5"); let _ = f5((match E::A(D(6)) { E::A(v47) => 3u8, E::B(v48, v49) if v49 => v48, _ => 4u8 }), None::<D>, (true, D(6)));
    show!("f5"); let _ = f5(8u8, Some(D(8)), (false, D(4)));
    show!("f5"); let _ = f5(risk(4u8), Some(D(3)), (true, D(1)));
}

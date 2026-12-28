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
fn f0(a0: i32, a1: D, a2: bool) -> usize {
    let _ = a1;
    let _ = (match E::A(mk(3u8)) { E::A(v1) => Some(pick(false, P { a: D(0), b: 0, c: D(10) }, P { a: D(8), b: 8, c: D(18) })), E::B(v2, v3) if v3 => Some(({ if let Some(v6) = (match (match None::<Option<usize>> { Some(v4) => None::<(E, D)>, None => None::<(E, D)> }) { Some(v5) => None::<&'static str>, None => Some("x") }) { let mut v7: (usize, Vec<usize>) = (7usize, Vec::<usize>::new());
    show!(1usize); } if true { return 1usize; } P { a: D(6), b: 6, c: D(16) } })), _ => None::<P> });
    7usize
}
fn f1(a0: u8, a1: D) -> P {
    P { c: D(5), b: 4u8, a: D(4) }
}
fn f2(a0: P) -> bool {
    ((once(|| true)) && false)
}
fn f3(a0: (u8, i32)) -> bool {
    let v23 = |v22: u8| { for v24 in 0..4u8 { show!(pick((if true { let mut v26: ((D, i32), E) = (((match Some(7usize) { Some(v25) => D(7), None => D(6) }), 1), E::A(D(0))); for v27 in 0..3u8 { let v28: E = E::C;
if false { break }     let _ = Some(E::B(1, false)); } false } else { true }), 3u8, 7u8));
    let v29: P = P { a: D(4), b: 4, c: D(14) }; } P { a: D(2), b: 2, c: D(12) } }; let _ = v23(7u8); let _ = v23(4);
    true
}
fn f4(a0: u8, a1: Vec<&'static str>) -> Vec<D> {
    let _ = (match Some("x") { Some(v31) => pick(f2(P { a: D(6), b: 6, c: D(16) }), P { c: D(3), b: a0, a: D(4) }, pick(true, P { a: D(5), b: 5, c: D(15) }, P { a: D(5), b: 5, c: D(15) })), None => P { a: D(0), b: 0, c: D(10) } });
    Vec::<D>::new()
}
fn f5(a0: (D, D), a1: (D, &'static str), a2: D) -> Vec<D> {
    let mut v39: (u8, Option<E>) = ({ if let Some(v34) = None::<(&'static str, i32)> { if let Some(v35) = Some(Vec::<usize>::new()) { show!(1u8);
    let v36: Vec<(E, D)> = Vec::<(E, D)>::new(); }
    let v38 = |v37: u8| { show!(true); (D(6), D(8)) }; let _ = v38(3u8); let _ = v38(6); } (2u8, Some(E::A(D(3)))) });
    Vec::<D>::new()
}
fn main() {
    show!("f0"); let _ = f0((if true { let _ = Some(P { a: D(6), b: 6, c: D(16) }); let mut v8: D = D(6); 6 } else { let mut v9: usize = 4usize; let mut v10: usize = 6usize; 1 }), D(6), true);
    show!("f0"); let _ = f0(4, once(|| D(8)), true);
    show!("f0"); let _ = f0(2, D(6u8), true);
    show!("f0"); let _ = f0((match E::B(1, false) { E::A(v11) => 1, E::B(v12, v13) if v13 => 0, _ => 3 }), D(3), true);
    show!("f1"); let _ = f1((D(3)).eat(), D(1u8));
    show!("f1"); let _ = f1(pick(true, 3u8, 6u8), D(7));
    show!("f1"); let _ = f1((if true { let mut v14: E = E::C; let v15: u8 = 6u8; 7u8 } else { for v16 in 0..3u8 { let mut v17: Option<usize> = Some(5usize);
    let v18: u8 = v16; } 4u8 }), D(7));
    show!("f1"); let _ = f1(p(8u8), ({ if true { let _ = Some(7u8);
    if true { let v19: Option<P> = Some(P { a: D(1), b: 1, c: D(11) });
    let mut v20: Option<u8> = None::<u8>; } else { let v21: u8 = 2u8; } } D(0) }));
    show!("f2"); let _ = f2(P { c: D(3), b: 6u8, a: D(6) });
    show!("f2"); let _ = f2(app(|_| P { a: D(2), b: 2, c: D(12) }, 6u8));
    show!("f2"); let _ = f2(P { c: D(4), b: 0u8, a: D(1) });
    show!("f2"); let _ = f2(pick(false, P { a: D(2), b: 2, c: D(12) }, P { a: D(4), b: 4, c: D(14) }));
    show!("f3"); let _ = f3((match None::<&'static str> { Some(v30) => (4u8, 3), None => (5u8, 2) }));
    show!("f3"); let _ = f3((4u8, 8));
    show!("f3"); let _ = f3((4u8, 1));
    show!("f3"); let _ = f3((7u8, 6));
    show!("f4"); let _ = f4(({ let v32: D = D(4); let _ = Some("x"); 1u8 }), Vec::<&'static str>::new());
    show!("f4"); let _ = f4((D(2)).eat(), pick(true, Vec::<&'static str>::new(), Vec::<&'static str>::new()));
    show!("f4"); let _ = f4(p(4u8), pick(true, Vec::<&'static str>::new(), Vec::<&'static str>::new()));
    show!("f4"); let _ = f4(0u8, (if true { let mut v33: D = D(3); Vec::<&'static str>::new() } else { let _ = None::<u8>; show!(false); Vec::<&'static str>::new() }));
    show!("f5"); let _ = f5((D(1), D(3)), (D(0), "yy"), D(6));
    show!("f5"); let _ = f5((D(7), D(7)), (D(3), "yy"), D(8));
    show!("f5"); let _ = f5((D(5), D(1)), (D(0), "yy"), D(3));
    show!("f5"); let _ = f5((D(6), D(8)), (match Some("x") { Some(v40) => (D(8), "x"), None => (D(8), "") }), D(8));
}

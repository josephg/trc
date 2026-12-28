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
fn f0(a0: P, a1: D) -> E {
    show!(((p(((5u8 + 4u8) % 60)) + 3u8) % 60));
    show!((match (pick(true, Some(4u8), Some(8u8))).map(|v1| 8usize) { Some(v2) => v2, None => 2usize }));
    E::B(7, true)
}
fn f1(a0: E, a1: P) -> E {
    let v4: Vec<&'static str> = ({ let mut v3: Vec<&'static str> = Vec::new(); v3.push(p("")); v3 });
    let _ = once(|| (if true { Vec::<usize>::new() } else { if ((4usize) < (8usize)) { show!(8);
    let v5: E = E::A(D(6)); } Vec::<usize>::new() }));
    E::C
}
fn f2(a0: Vec<D>, a1: Option<usize>) -> D {
    pick((match E::B(1, false) { E::A(v8) => true, E::B(v9, v10) if v10 => false, _ => false }), D(7), D(8))
}
fn f3() -> usize {
    let mut v19: u8 = (app(|_| P { c: D(8), b: 1u8, a: D(5) }, 3u8)).b;
    let _ = once(|| ({ let mut v20: Vec<u8> = Vec::new(); v20.push(3u8); v20 }));
    if let Some(v24) = pick((match E::A(D(6)) { E::A(v21) => false, E::B(v22, v23) if v23 => false, _ => true }), Some((E::C, D(4))), Some((E::A(D(0)), D(5)))) { let mut v25: bool = false;
    show!("x"); }
    5usize
}
fn f4(a0: bool, a1: usize) -> i32 {
    if a0 { return (6 * 7 % 20); }
    for v26 in 0..3u8 { for v27 in 0..3u8 { let mut v33: D = (if true { if a0 { show!(2u8); } else { let v28: D = D(1); } let v29: Option<usize> = Some(4usize); D(5) } else { for v30 in 0..2u8 { if a0 { show!(5u8);
    show!(false); } else { let v31: D = D(1); }
    let v32: E = E::C; } D(4) });
    let v34: &'static str = "yy"; }
if true { break }     let v35: Option<Vec<u8>> = Some(Vec::<u8>::new()); }
    5
}
fn f5(a0: &'static str, a1: (P, D)) -> E {
    let v40: P = (match E::A(pick(true, D(1), D(4))) { E::A(v37) => P { a: D(0), b: 0, c: D(10) }, E::B(v38, v39) if v39 => P { a: D(2), b: 2, c: D(12) }, _ => P { a: D(4), b: 4, c: D(14) } });
    E::A(D(6))
}
fn main() {
    show!("f0"); let _ = f0(pick(false, P { a: D(1), b: 1, c: D(11) }, P { a: D(3), b: 3, c: D(13) }), D(5));
    show!("f0"); let _ = f0(P { c: D(5), b: 3u8, a: D(7) }, D(6));
    show!("f0"); let _ = f0(P { c: D(1), b: 3u8, a: D(5) }, D(4));
    show!("f0"); let _ = f0(P { c: D(6), b: 6u8, a: D(2) }, D(1));
    show!("f1"); let _ = f1((if false { if false { let _ = Vec::<D>::new();
    let _ = D(5); } else { let mut v6: D = D(4); } E::A(D(0)) } else { E::A(D(3)) }), P { a: D(6), b: 6, c: D(16) });
    show!("f1"); let _ = f1(pick(false, E::B(1, false), E::C), P { a: D(3), b: 3, c: D(13) });
    show!("f1"); let _ = f1(f0(P { a: D(6), b: 6, c: D(16) }, D(5)), P { a: D(3), b: 3, c: D(13) });
    show!("f1"); let _ = f1((if true { E::C } else { let _ = Some(D(6)); let v7: Option<E> = Some(E::B(7, true)); E::A(D(3)) }), P { a: D(5), b: 5, c: D(15) });
    show!("f2"); let _ = f2(({ let mut v11: Vec<D> = Vec::new(); v11.push(D(1)); v11 }), Some(0usize));
    show!("f2"); let _ = f2(({ let mut v12: u8 = 0u8; let v13: D = D(1); Vec::<D>::new() }), Some(1usize));
    show!("f2"); let _ = f2((if false { for v14 in 0..2u8 { let mut v15: P = P { a: D(8), b: 8, c: D(18) };
if false { break }     let _ = (3u8, 5usize); } Vec::<D>::new() } else { let v16: bool = false; Vec::<D>::new() }), None::<usize>);
    show!("f2"); let _ = f2(({ let mut v17: Vec<D> = Vec::new(); v17.push(D(3)); v17 }), (if true { None::<usize> } else { let v18: (Option<D>, Vec<bool>) = (Some(D(5)), Vec::<bool>::new()); Some(6usize) }));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(!true, app(|_| 7usize, 1u8));
    show!("f4"); let _ = f4(pick(false, true, false), 3usize);
    show!("f4"); let _ = f4(((7usize) < (5usize)), 5usize);
    show!("f4"); let _ = f4((if false { false } else { let mut v36: i32 = 6; let _ = (D(0), P { a: D(4), b: 4, c: D(14) }); true }), 5usize);
    show!("f5"); let _ = f5((match E::C { E::A(v41) => "yy", E::B(v42, v43) if v43 => "", _ => "yy" }), (P { a: D(2), b: 2, c: D(12) }, D(8)));
    show!("f5"); let _ = f5((match None::<E> { Some(v44) => "yy", None => "" }), (P { a: D(8), b: 8, c: D(18) }, D(4)));
    show!("f5"); let _ = f5("x", (P { a: D(2), b: 2, c: D(12) }, D(2)));
    show!("f5"); let _ = f5((match None::<u8> { Some(v45) => "yy", None => "yy" }), (P { a: D(4), b: 4, c: D(14) }, D(1)));
}

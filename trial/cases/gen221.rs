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
fn f0(a0: u8, a1: (bool, u8), a2: Vec<&'static str>) -> (D, i32) {
    for v1 in 0..4u8 { if pick(false, false, false) { continue }     if let Some(v2) = Some((P { a: D(8), b: 8, c: D(18) }).b) {  } }
    (D(4), 8)
}
fn f1() -> u8 {
    let v5 = |v4: u8| { ({ let _ = P { c: (P { c: D(6), b: v4, a: D(2) }).a, b: ((pick(true, 2usize, 6usize)) as u8), a: D(3) }; "x" }) }; let _ = v5(0u8); let _ = v5(8);
    8u8
}
fn f2(a0: u8) -> Option<E> {
    (match E::C { E::A(v6) => Some(E::C), E::B(v7, v8) if v8 => Some(E::A(D(3))), _ => Some(E::B(4, false)) })
}
fn f3() -> P {
    P { c: (match E::B(4, false) { E::A(v12) => D(6), E::B(v13, v14) if v14 => D(1), _ => D(5) }), b: 5u8, a: D(0) }
}
fn f4(a0: u8, a1: P, a2: i32) -> Vec<P> {
    let _ = ({ let mut v15: Vec<usize> = Vec::new(); v15.push((match None::<usize> { Some(v16) => v16, None => 3usize })); v15 });
    let v18: P = P { c: D((match Some(1) { Some(v17) => 2u8, None => a0 })), b: ((p(0)) as u8), a: mk(risk(6u8)) };
    if ((pick(true, true, true)) || (match Some(0) { Some(v19) => true, None => false })) { if ((6usize) < (5usize)) { return (if false { for v20 in 0..4u8 { let mut v32: u8 = (match (match (match E::A(D(6)) { E::A(v21) => E::B(1, false), E::B(v22, v23) if v23 => E::A(D(6)), _ => E::B(1, false) }) { E::A(v24) => (match None::<&'static str> { Some(v27) => None::<D>, None => Some(D(1)) }), E::B(v25, v26) if v26 => Some(D(2)), _ => Some(D(4)) }) { Some(v28) => (match E::B(2u8, true) { E::A(v29) => p(2u8), E::B(v30, v31) if v31 => ((3usize) as u8), _ => pick(true, 6u8, v20) }), None => 0u8 });
    let mut v33: u8 = a0; } Vec::<P>::new() } else { if true { let v34: D = D(8); } else { for v35 in 0..2u8 { show!(1u8);
    let mut v36: D = D(5); } } let mut v37: (Option<usize>, D) = (Some(6usize), D(2)); Vec::<P>::new() }); } }
    Vec::<P>::new()
}
fn f5(a0: E, a1: &'static str) -> usize {
    let mut v41: Vec<E> = ({ let mut v39: Vec<E> = Vec::new(); v39.push(E::A((match Some(Some(true)) { Some(v40) => D(1), None => D(2) }))); v39 });
    (match E::B(4, false) { E::A(v42) => 3usize, E::B(v43, v44) if v44 => 4usize, _ => 8usize })
}
fn main() {
    show!("f0"); let _ = f0(app(|_| 2u8, 2u8), (if true { let _ = (4usize, 6usize); (false, 0u8) } else { let mut v3: E = E::C; show!(true); (true, 2u8) }), Vec::<&'static str>::new());
    show!("f0"); let _ = f0((P { a: D(2), b: 2, c: D(12) }).b, (true, 8u8), Vec::<&'static str>::new());
    show!("f0"); let _ = f0(risk(6u8), (if false { let _ = D(1); (true, 5u8) } else { show!(0u8); show!(5); (false, 3u8) }), Vec::<&'static str>::new());
    show!("f0"); let _ = f0((P { a: D(4), b: 4, c: D(14) }).b, (true, 4u8), Vec::<&'static str>::new());
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(f1());
    show!("f2"); let _ = f2((match Some(Vec::<i32>::new()) { Some(v9) => 4u8, None => 1u8 }));
    show!("f2"); let _ = f2((if false { let v11 = |v10: u8| { show!(true); "yy" }; let _ = v11(8u8); let _ = v11(4); let _ = D(8); 5u8 } else { let _ = Vec::<u8>::new(); 0u8 }));
    show!("f2"); let _ = f2(f1());
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(((5u8) * 8u8 % 20), (match Some(D(3)) { Some(v38) => P { a: D(0), b: 0, c: D(10) }, None => P { a: D(4), b: 4, c: D(14) } }), 5);
    show!("f4"); let _ = f4(pick(true, 0u8, 0u8), P { a: D(1), b: 1, c: D(11) }, 1);
    show!("f4"); let _ = f4((D(6)).get(), f3(), 2);
    show!("f4"); let _ = f4(pick(true, 5u8, 2u8), P { a: D(1), b: 1, c: D(11) }, 7);
    show!("f5"); let _ = f5(E::A(D(1)), (match Some(P { a: D(4), b: 4, c: D(14) }) { Some(v45) => "x", None => "" }));
    show!("f5"); let _ = f5(E::A(D(3)), "");
    show!("f5"); let _ = f5(E::A(D(8)), (match E::C { E::A(v46) => "", E::B(v47, v48) if v48 => "", _ => "" }));
    show!("f5"); let _ = f5((match E::C { E::A(v49) => E::B(4, false), E::B(v50, v51) if v51 => E::C, _ => E::A(D(0)) }), "yy");
}

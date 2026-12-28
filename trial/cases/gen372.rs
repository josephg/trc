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
fn f0(a0: D) -> D {
    let v2 = |v1: u8| { let _ = (6, app(|_| 4usize, 1u8)); let _ = app(|_| once(|| (match Some(5) { Some(v3) => Vec::<P>::new(), None => Vec::<P>::new() })), 7u8); ({ v1 }) }; let _ = v2(4u8); let _ = v2(7);
    D(3)
}
fn f1(a0: (P, D), a1: u8) -> Option<P> {
    Some((if false { P { a: D(2), b: 2, c: D(12) } } else { let _ = E::B(7, true); P { a: D(2), b: 2, c: D(12) } }))
}
fn f2(a0: E, a1: Vec<D>) -> Option<bool> {
    let mut v6: bool = ((match Some(D(3)) { Some(v5) => 4usize, None => 0usize }) == (a1.len()));
    if let Some(v7) = once(|| once(|| Some(2u8))) { if (match E::C { E::A(v8) => false, E::B(v9, v10) if v10 => false, _ => true }) { return Some(false); }
    let mut v11: Option<P> = (Some(Some(P { a: D(1), b: 1, c: D(11) })))?; }
    let v20: Option<bool> = Some((if v6 { for v12 in 0..2u8 { show!((v6 && ({ (match E::A(D(0)) { E::A(v13) => v6, E::B(v14, v15) if v15 => true, _ => v6 }) })));
    show!(((if v6 { v6 = v6; let _ = Some(D(0)); false } else { if let Some(v16) = None::<i32> { let v17: i32 = 3;
    let mut v18: u8 = 3u8; } v6 }) || v6)); } Some(true) } else { v6 = v6; let mut v19: Option<E> = Some(E::C); Some(false) })?);
    v20
}
fn f3(a0: E, a1: D, a2: E) -> u8 {
    if (match E::C { E::A(v22) => true, E::B(v23, v24) if v24 => true, _ => false }) { return 5u8; }
    4u8
}
fn f4() -> Option<bool> {
    if ((pick(true, 0, 0)) == 1) { if (if true { false } else { show!((match (if (false || false) { E::A(D(3)) } else { let _ = P { c: D(6u8), b: (match E::C { E::A(v30) => 2u8, E::B(v31, v32) if v32 => 4u8, _ => 3u8 }), a: D(3) }; E::C }) { E::A(v33) => 3, E::B(v34, v35) if v35 => 5, _ => 5 })); true }) { return Some(false); }
    if let Some(v36) = Some(1usize) { if true { return Some(true); }
    show!(0u8); } }
    None::<bool>
}
fn f5() -> D {
    mk(({ show!(3usize); 8u8 }))
}
fn main() {
    show!("f0"); let _ = f0(mk(0u8));
    show!("f0"); let _ = f0(D(1u8));
    show!("f0"); let _ = f0(pick(true, D(3), D(6)));
    show!("f0"); let _ = f0((match None::<usize> { Some(v4) => D(4), None => D(8) }));
    show!("f1"); let _ = f1((P { a: D(7), b: 7, c: D(17) }, D(2)), 2u8);
    show!("f1"); let _ = f1((P { a: D(8), b: 8, c: D(18) }, D(0)), 6u8);
    show!("f1"); let _ = f1((P { a: D(4), b: 4, c: D(14) }, D(6)), risk(8u8));
    show!("f1"); let _ = f1((P { a: D(0), b: 0, c: D(10) }, D(5)), app(|_| 8u8, 7u8));
    show!("f2"); let _ = f2(E::A(D(6)), pick(true, Vec::<D>::new(), Vec::<D>::new()));
    show!("f2"); let _ = f2(E::B(3u8, true), Vec::<D>::new());
    show!("f2"); let _ = f2(pick(false, E::C, E::C), Vec::<D>::new());
    show!("f2"); let _ = f2((match Some(1u8) { Some(v21) => E::C, None => E::C }), Vec::<D>::new());
    show!("f3"); let _ = f3(E::B(0u8, true), D(1), E::A(D(0)));
    show!("f3"); let _ = f3(E::B(8u8, true), D(7), E::A(D(6)));
    show!("f3"); let _ = f3(E::C, ({ for v25 in 0..2u8 { let _ = Some(P { a: D(6), b: 6, c: D(16) });
if false { continue }     let _ = P { a: D(2), b: 2, c: D(12) }; } let v27 = |v26: u8| { let v28: i32 = 4; let mut v29: Option<u8> = Some(6u8); 5u8 }; let _ = v27(1u8); let _ = v27(0); D(3) }), E::B(1, false));
    show!("f3"); let _ = f3(app(|_| E::B(4, false), 3u8), mk(5u8), E::A(D(0)));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

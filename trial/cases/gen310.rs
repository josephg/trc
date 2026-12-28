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
fn f0(a0: D) -> usize {
    if let Some(v1) = Some(a0) { let mut v5: (E, Option<usize>) = ((match E::B(2u8, true) { E::A(v2) => E::A(D(6)), E::B(v3, v4) if v4 => E::C, _ => E::C }), Some(8usize));
    let mut v6: (D, bool) = (D(2), true); }
    1usize
}
fn f1(a0: D, a1: usize) -> Vec<D> {
    (match E::A(D(8)) { E::A(v7) => Vec::<D>::new(), E::B(v8, v9) if v9 => Vec::<D>::new(), _ => Vec::<D>::new() })
}
fn f2(a0: &'static str) -> P {
    let mut v17: P = pick(({ false }), pick(((5usize) < (3usize)), P { c: D(3), b: 8u8, a: D(8) }, once(|| P { a: D(6), b: 6, c: D(16) })), P { c: (match None::<i32> { Some(v14) => D(5), None => D(3) }), b: risk(2u8), a: ({ if true { return P { a: D(1), b: 1, c: D(11) }; } if let Some(v15) = Some(3) { let v16: u8 = 1u8;
    if true { return P { a: D(1), b: 1, c: D(11) }; } } D(0) }) });
    v17
}
fn f3() -> D {
    D(once(|| 0u8))
}
fn f4(a0: D, a1: u8, a2: i32) -> P {
    show!((if (match E::B(a1, true) { E::A(v20) => (match E::C { E::A(v23) => true, E::B(v24, v25) if v25 => v25, _ => true }), E::B(v21, v22) if v22 => (v22 || false), _ => true }) { if let Some(v26) = None::<D> { let v27: bool = false;
    let mut v28: i32 = 6; } 1u8 } else { let v29: bool = true; let mut v30: &'static str = "x"; 4u8 }));
    P { a: D(0), b: 0, c: D(10) }
}
fn f5() -> D {
    (if (8 == 7) { if let Some(v36) = Some(E::B(7, true)) { let mut v37: Option<(P, i32)> = None::<(P, i32)>;
    v37 = Some((P { a: D(1), b: 1, c: D(11) }, 8)); } let v38: Vec<E> = Vec::<E>::new(); D(8) } else { let v40 = |v39: u8| { show!(true); let v41: u8 = 6u8; 5u8 }; let _ = v40(7u8); let _ = v40(8); D(2) })
}
fn main() {
    show!("f0"); let _ = f0(D(4u8));
    show!("f0"); let _ = f0(({ D(8) }));
    show!("f0"); let _ = f0(pick(true, D(7), D(4)));
    show!("f0"); let _ = f0(app(|_| D(1), 1u8));
    show!("f1"); let _ = f1(D(3), ({ 2usize }));
    show!("f1"); let _ = f1((P { a: D(1), b: 1, c: D(11) }).a, pick(false, 7usize, 8usize));
    show!("f1"); let _ = f1((if false { let mut v10: &'static str = "yy"; D(5) } else { show!(1u8); D(4) }), 3usize);
    show!("f1"); let _ = f1((match E::A(D(0)) { E::A(v11) => D(4), E::B(v12, v13) if v13 => D(6), _ => D(0) }), 2usize);
    show!("f2"); let _ = f2((match None::<D> { Some(v18) => "x", None => "x" }));
    show!("f2"); let _ = f2(p(""));
    show!("f2"); let _ = f2((if true { "" } else { let v19: usize = 1usize; "x" }));
    show!("f2"); let _ = f2(p("x"));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(({ D(0) }), (P { a: D(8), b: 8, c: D(18) }).b, 7);
    show!("f4"); let _ = f4((match Some(E::C) { Some(v31) => D(6), None => D(1) }), 1u8, 3);
    show!("f4"); let _ = f4((match None::<D> { Some(v32) => D(2), None => D(6) }), 3u8, 8);
    show!("f4"); let _ = f4(D(8u8), (match E::B(7, true) { E::A(v33) => 6u8, E::B(v34, v35) if v35 => 4u8, _ => 6u8 }), 3);
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

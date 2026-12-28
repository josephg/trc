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
fn f0(a0: P, a1: u8, a2: usize) -> D {
    if !((5u8) < a1) { let mut v1: D = a0.c;
    let v5: E = (match (if pick(false, true, true) { if true { let v3 = |v2: u8| { let _ = D(8); 4 }; let _ = v3(0u8); let _ = v3(7); } None::<(i32, P)> } else { v1 = D(4); None::<(i32, P)> }) { Some(v4) => E::A(D(6)), None => E::B(7, true) }); }
    D(0)
}
fn f1(a0: E, a1: u8) -> P {
    P { c: D(5), b: a1, a: D(2) }
}
fn f2() -> bool {
    (((4usize) < (4usize)) && false)
}
fn f3(a0: &'static str, a1: usize) -> usize {
    if ((match E::C { E::A(v9) => 2usize, E::B(v10, v11) if v11 => 4usize, _ => a1 }) < (if false { 1usize } else { let v13 = |v12: u8| { show!(6); let mut v14: u8 = v12; D(6) }; let _ = v13(2u8); let _ = v13(8); 0usize })) { if true { return a1; } } else { let mut v15: D = D(6); }
    0usize
}
fn f4() -> D {
    (match (if true { let v16: &'static str = ""; Some(D(1)) } else { if let Some(v17) = None::<E> { for v18 in 0..3u8 { if let Some(v19) = Some(E::C) { for v20 in 0..3u8 { if let Some(v21) = Some(6u8) { let mut v22: u8 = v21;
    let mut v23: u8 = v21; }
if false { continue }     let _ = D(3); }
    let v24: bool = false; }
    let mut v25: usize = 2usize; }
    let mut v26: Option<u8> = None::<u8>; } Some(D(7)) }) { Some(v27) => v27, None => D(2) })
}
fn f5(a0: &'static str, a1: Option<D>, a2: (D, i32)) -> (D, E) {
    (D(1), E::A(D(0)))
}
fn main() {
    show!("f0"); let _ = f0(app(|_| P { a: D(6), b: 6, c: D(16) }, 2u8), ((2u8 + 8u8) % 60), 7usize);
    show!("f0"); let _ = f0(P { c: D(2), b: 0u8, a: D(5) }, 0u8, 3usize);
    show!("f0"); let _ = f0(({ P { a: D(1), b: 1, c: D(11) } }), (if false { let _ = Some("x"); 5u8 } else { let mut v6: D = D(6); if true { let mut v7: Option<Vec<&'static str>> = Some(Vec::<&'static str>::new()); } 5u8 }), 7usize);
    show!("f0"); let _ = f0(P { a: D(4), b: 4, c: D(14) }, once(|| 0u8), 3usize);
    show!("f1"); let _ = f1(E::A(D(4)), risk(2u8));
    show!("f1"); let _ = f1(E::A(D(3)), (match Some(1u8) { Some(v8) => 0u8, None => 8u8 }));
    show!("f1"); let _ = f1(E::B(4u8, true), 8u8);
    show!("f1"); let _ = f1(pick(false, E::C, E::C), 3u8);
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(p(""), pick(false, 0usize, 3usize));
    show!("f3"); let _ = f3(p(""), 5usize);
    show!("f3"); let _ = f3(pick(false, "", ""), 0usize);
    show!("f3"); let _ = f3(once(|| ""), ((2usize) * 1usize % 20));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(p("x"), (match E::A(D(3)) { E::A(v28) => Some(D(4)), E::B(v29, v30) if v30 => None::<D>, _ => Some(D(2)) }), (D(1), 3));
    show!("f5"); let _ = f5(p(""), Some(D(0)), (D(5), 2));
    show!("f5"); let _ = f5(p("x"), Some(D(5)), (D(8), 6));
    show!("f5"); let _ = f5(pick(false, "x", "yy"), Some(D(4)), (D(1), 8));
}

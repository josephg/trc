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
fn f0() -> usize {
    6usize
}
fn f1(a0: u8, a1: P, a2: i32) -> (D, P) {
    let mut v8: D = (match (if (if true { show!((a2 < ({ 0 }))); let mut v1: &'static str = "yy"; true } else { false }) { let v2: Option<P> = None::<P>; E::C } else { for v3 in 0..4u8 { let _ = Vec::<u8>::new();
if true { continue }     let mut v4: E = E::A(D(3)); } show!(a0); E::A(D(0)) }) { E::A(v5) => v5, E::B(v6, v7) if v7 => D(2), _ => D(3) });
    (D(4), P { a: D(2), b: 2, c: D(12) })
}
fn f2(a0: i32) -> P {
    app(|_| (match E::C { E::A(v12) => P { a: D(4), b: 4, c: D(14) }, E::B(v13, v14) if v14 => P { a: D(5), b: 5, c: D(15) }, _ => P { a: D(2), b: 2, c: D(12) } }), 8u8)
}
fn f3(a0: P, a1: usize, a2: P) -> Vec<usize> {
    let _ = pick(once(|| false), pick(((0usize) < a1), (6u8, ""), (2u8, "")), (0u8, "yy"));
    Vec::<usize>::new()
}
fn f4() -> Option<P> {
    app(|_| Some(P { a: D(3), b: 3, c: D(13) }), 5u8)
}
fn f5(a0: i32) -> u8 {
    if let Some(v31) = ({ let v24 = |v23: u8| { ({ for v25 in 0..4u8 { show!(({ let _ = E::B(v23, ({ show!(v25); (match E::A(D(6)) { E::A(v26) => true, E::B(v27, v28) if v28 => false, _ => true }) })); 0usize }));
if false { break }     let v30 = |v29: u8| { 7u8 }; let _ = v30(1u8); let _ = v30(5); } let _ = D(6); (P { a: D(3), b: 3, c: D(13) }, false) }) }; let _ = v24(5u8); let _ = v24(4); Some(P { a: D(0), b: 0, c: D(10) }) }) { let v32: i32 = a0; }
    4u8
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(({ let _ = Some(P { a: D(5), b: 5, c: D(15) }); 6u8 }), P { a: D(3), b: 3, c: D(13) }, 8);
    show!("f1"); let _ = f1(1u8, once(|| P { a: D(7), b: 7, c: D(17) }), 6);
    show!("f1"); let _ = f1((match E::C { E::A(v9) => 0u8, E::B(v10, v11) if v11 => 6u8, _ => 4u8 }), P { a: D(8), b: 8, c: D(18) }, 2);
    show!("f1"); let _ = f1((7 as u8), app(|_| P { a: D(5), b: 5, c: D(15) }, 6u8), 5);
    show!("f2"); let _ = f2(p(7));
    show!("f2"); let _ = f2((match E::A(D(6)) { E::A(v15) => 7, E::B(v16, v17) if v17 => 0, _ => 0 }));
    show!("f2"); let _ = f2(({ 1 }));
    show!("f2"); let _ = f2((if true { 5 } else { let v19 = |v18: u8| { 8u8 }; let _ = v19(3u8); let _ = v19(5); 3 }));
    show!("f3"); let _ = f3(P { a: D(7), b: 7, c: D(17) }, 3usize, P { a: D(1), b: 1, c: D(11) });
    show!("f3"); let _ = f3((match E::B(7, true) { E::A(v20) => P { a: D(3), b: 3, c: D(13) }, E::B(v21, v22) if v22 => P { a: D(1), b: 1, c: D(11) }, _ => P { a: D(4), b: 4, c: D(14) } }), 1usize, P { a: D(4), b: 4, c: D(14) });
    show!("f3"); let _ = f3(P { c: D(2), b: 5u8, a: D(4) }, 7usize, P { a: D(1), b: 1, c: D(11) });
    show!("f3"); let _ = f3(P { c: D(7), b: 6u8, a: D(1) }, 4usize, P { a: D(2), b: 2, c: D(12) });
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((match None::<Option<u8>> { Some(v33) => 3, None => 3 }));
    show!("f5"); let _ = f5(({ 6 }));
    show!("f5"); let _ = f5(((5usize) as i32));
    show!("f5"); let _ = f5((6 * 8 % 20));
}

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
fn f0(a0: u8, a1: bool) -> E {
    (match E::A(D(6)) { E::A(v1) => E::A(v1), E::B(v2, v3) if v3 => E::C, _ => E::C })
}
fn f1() -> bool {
    once(|| (true || false))
}
fn f2(a0: D, a1: u8) -> Option<&'static str> {
    (match (None::<Option<D>>)? { Some(v5) => None::<&'static str>, None => None::<&'static str> })
}
fn f3(a0: P) -> Option<D> {
    let mut v16: u8 = ({ let mut v10: bool = (match Some(None::<usize>) { Some(v9) => true, None => true }); if let Some(v11) = Some(Vec::<D>::new()) { for v12 in 0..2u8 { let mut v13: Vec<D> = Vec::<D>::new();
    if false { v13 = v13;
    let mut v14: u8 = v12; } }
    let v15: &'static str = "yy"; } 7u8 });
    Some(D(1))
}
fn f4() -> P {
    for v18 in 0..3u8 { if ({ if true { for v19 in 0..3u8 { let v20: P = P { a: D(0), b: 0, c: D(10) };
if false { continue }     let _ = Some(1u8); }
    let _ = D(1); } else { if let Some(v21) = Some(Vec::<E>::new()) { show!(8); } } false }) { let mut v22: E = E::C;
    let v23: u8 = 2u8; } else { show!(8usize); }
    if let Some(v24) = Some(3usize) { let v26 = |v25: u8| { "yy" }; let _ = v26(5u8); let _ = v26(7);
    if false { let v28 = |v27: u8| { let v29: (Vec<P>, bool) = (Vec::<P>::new(), true); show!(v24); (D(8), 1) }; let _ = v28(5u8); let _ = v28(1);
    show!(""); } } }
    P { a: D(0), b: 0, c: D(10) }
}
fn f5(a0: u8) -> usize {
    app(|_| (if true { 6usize } else { let _ = (8u8, 7); 8usize }), 2u8)
}
fn main() {
    show!("f0"); let _ = f0(app(|_| 1u8, 3u8), pick(false, false, false));
    show!("f0"); let _ = f0(app(|_| 3u8, 3u8), (match Some(Vec::<&'static str>::new()) { Some(v4) => false, None => false }));
    show!("f0"); let _ = f0(((0u8) * 6u8 % 20), !true);
    show!("f0"); let _ = f0((if false { show!(""); 4u8 } else { let _ = E::C; let _ = D(3); 1u8 }), false);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(mk(3u8), pick(false, 6u8, 6u8));
    show!("f2"); let _ = f2(D(2u8), (D(8)).get());
    show!("f2"); let _ = f2(once(|| D(0)), (match E::A(D(0)) { E::A(v6) => 7u8, E::B(v7, v8) if v8 => 8u8, _ => 8u8 }));
    show!("f2"); let _ = f2(D(1), ((4u8 + 4u8) % 60));
    show!("f3"); let _ = f3((match Some(8u8) { Some(v17) => P { a: D(2), b: 2, c: D(12) }, None => P { a: D(5), b: 5, c: D(15) } }));
    show!("f3"); let _ = f3(P { c: D(7), b: 4u8, a: D(3) });
    show!("f3"); let _ = f3(P { c: D(6), b: 7u8, a: D(7) });
    show!("f3"); let _ = f3(P { a: D(8), b: 8, c: D(18) });
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(risk(4u8));
    show!("f5"); let _ = f5(pick(true, 5u8, 5u8));
    show!("f5"); let _ = f5(size(D(0)));
    show!("f5"); let _ = f5(0u8);
}

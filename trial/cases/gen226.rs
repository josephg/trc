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
fn f0() -> Option<usize> {
    let mut v16: u8 = ((({ (match None::<bool> { Some(v1) => 0u8, None => 6u8 }) }) + ({ let v15: &'static str = (if (match E::C { E::A(v2) => true, E::B(v3, v4) if v4 => v4, _ => true }) { let mut v5: Vec<bool> = Vec::<bool>::new(); if let Some(v6) = None::<Option<&'static str>> { let v7: u8 = 8u8;
    let mut v8: D = D(3); } "x" } else { let mut v9: P = P { a: D(7), b: 7, c: D(17) }; for v10 in 0..3u8 { for v11 in 0..2u8 { for v12 in 0..3u8 { let mut v13: E = E::B(4, false);
if true { continue }     v9 = P { a: D(6), b: 6, c: D(16) }; }
if true { continue }     let mut v14: Option<P> = Some(P { a: D(7), b: 7, c: D(17) }); }
    let _ = D(8); } "yy" }); Some(2u8) })?) % 60);
    None::<usize>
}
fn f1(a0: Vec<P>) -> Vec<D> {
    (if once(|| false) { let v18 = |v17: u8| { let _ = Vec::<u8>::new(); Vec::<u8>::new() }; let _ = v18(5u8); let _ = v18(2); Vec::<D>::new() } else { if let Some(v19) = Some(4) { let v21 = |v20: u8| { E::B(7, true) }; let _ = v21(0u8); let _ = v21(5); } if let Some(v22) = Some(false) { if let Some(v23) = Some((3u8, D(8))) { let v24: (Vec<usize>, Option<u8>) = (Vec::<usize>::new(), Some(3u8));
    let _ = P { a: D(1), b: 1, c: D(11) }; }
    let _ = Vec::<E>::new(); } Vec::<D>::new() })
}
fn f2() -> P {
    let _ = once(|| E::B(1, false));
    ({ let mut v32: D = D(8); let v33: D = v32; P { a: D(7), b: 7, c: D(17) } })
}
fn f3() -> Vec<i32> {
    if !(true && false) { let v34: D = D(2); }
    Vec::<i32>::new()
}
fn f4() -> D {
    mk(8u8)
}
fn f5(a0: Option<u8>, a1: E, a2: (&'static str, u8)) -> bool {
    let mut v38: Option<P> = Some((match a1 { E::A(v35) => P { c: D(2), b: 1u8, a: v35 }, E::B(v36, v37) if v37 => pick(true, P { a: D(7), b: 7, c: D(17) }, P { a: D(8), b: 8, c: D(18) }), _ => P { a: D(8), b: 8, c: D(18) } }));
    true
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((if true { Vec::<P>::new() } else { let mut v25: u8 = 3u8; Vec::<P>::new() }));
    show!("f1"); let _ = f1((match E::C { E::A(v26) => Vec::<P>::new(), E::B(v27, v28) if v28 => Vec::<P>::new(), _ => Vec::<P>::new() }));
    show!("f1"); let _ = f1(({ let mut v29: Vec<P> = Vec::new(); v29.push(P { a: D(7), b: 7, c: D(17) }); v29 }));
    show!("f1"); let _ = f1((if false { let mut v30: Option<D> = None::<D>; let mut v31: Option<P> = Some(P { a: D(3), b: 3, c: D(13) }); Vec::<P>::new() } else { Vec::<P>::new() }));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(once(|| None::<u8>), E::A(D(8)), ("", 5u8));
    show!("f5"); let _ = f5(Some(6u8), E::A(D(6)), ("x", 1u8));
    show!("f5"); let _ = f5(pick(false, None::<u8>, None::<u8>), E::C, ("", 7u8));
    show!("f5"); let _ = f5((None::<u8>).map(|v39| 7u8), E::B(4, false), ("yy", 0u8));
}

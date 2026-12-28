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
fn f0(a0: E, a1: Vec<bool>, a2: usize) -> &'static str {
    ({ let v1: (D, D) = (D(8), D(4)); "x" })
}
fn f1() -> Option<D> {
    (if true { let v12: u8 = 8u8; let mut v13: usize = 0usize; Some(Some(D(0))) } else { None::<Option<D>> })?
}
fn f2() -> usize {
    (f0(E::A(D(0)), Vec::<bool>::new(), 8usize)).len()
}
fn f3() -> u8 {
    show!(((match E::B(5u8, true) { E::A(v14) => p(0usize), E::B(v15, v16) if v16 => ({ 3usize }), _ => ("yy").len() }) == (f2())));
    4u8
}
fn f4(a0: i32, a1: bool) -> Vec<D> {
    if a1 { return ({ let mut v17: Vec<D> = Vec::new(); v17.push(D(4)); v17 }); }
    Vec::<D>::new()
}
fn f5(a0: Option<u8>, a1: Option<bool>) -> Option<bool> {
    if let Some(v23) = (match Some(P { a: D(5), b: 5, c: D(15) }) { Some(v22) => Some(Vec::<P>::new()), None => Some(Vec::<P>::new()) }) { if (Some(false))? { for v24 in 0..4u8 { let v25: &'static str = p("");
    let _ = (P { c: D(6), b: 0u8, a: D(1) }, ((8u8 + v24) % 60)); } } else { if let Some(v28) = a0.map(|v26| ({ let v27: P = P { c: (P { a: D(4), b: 4, c: D(14) }).a, b: 3u8, a: mk(v26) }; let _ = (E::C, P { a: D(4), b: 4, c: D(14) }); 3usize })) { if true { return a1; }
    let mut v29: Option<Vec<i32>> = Some(Vec::<i32>::new()); } }
    let _ = Vec::<D>::new(); }
    a1
}
fn main() {
    show!("f0"); let _ = f0((match Some(Vec::<usize>::new()) { Some(v2) => E::C, None => E::B(4, false) }), Vec::<bool>::new(), 8usize);
    show!("f0"); let _ = f0((match E::C { E::A(v3) => E::A(D(3)), E::B(v4, v5) if v5 => E::A(D(6)), _ => E::C }), Vec::<bool>::new(), 1usize);
    show!("f0"); let _ = f0((match E::B(7, true) { E::A(v6) => E::B(1, false), E::B(v7, v8) if v8 => E::B(7, true), _ => E::A(D(6)) }), Vec::<bool>::new(), 8usize);
    show!("f0"); let _ = f0(E::A(D(0)), (match E::A(D(6)) { E::A(v9) => Vec::<bool>::new(), E::B(v10, v11) if v11 => Vec::<bool>::new(), _ => Vec::<bool>::new() }), 2usize);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(1, true);
    show!("f4"); let _ = f4((if false { let v18: usize = 3usize; 1 } else { 5 }), true);
    show!("f4"); let _ = f4(((8usize) as i32), true);
    show!("f4"); let _ = f4(2, (match E::A(D(6)) { E::A(v19) => false, E::B(v20, v21) if v21 => true, _ => true }));
    show!("f5"); let _ = f5((None::<u8>).map(|v30| v30), None::<bool>);
    show!("f5"); let _ = f5(once(|| None::<u8>), (Some(2u8)).map(|v31| true));
    show!("f5"); let _ = f5(None::<u8>, Some(true));
    show!("f5"); let _ = f5(pick(false, Some(2u8), Some(8u8)), None::<bool>);
}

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
fn f0(a0: D) -> u8 {
    (match None::<u8> { Some(v1) => (if true { let mut v2: &'static str = "x"; let mut v3: i32 = 5; 1u8 } else { let mut v4: i32 = 2; let v5: usize = 2usize; v1 }), None => 7u8 })
}
fn f1(a0: Option<u8>, a1: bool, a2: D) -> &'static str {
    if a1 { return "yy"; }
    let mut v18: Vec<&'static str> = ({ if (if a1 { for v10 in 0..3u8 { if ((if false { 4usize } else { let mut v11: E = E::B(1, false); 7usize }) == (0usize)) { let _ = Vec::<E>::new();
    let mut v12: usize = 7usize; } else {  }
    if let Some(v13) = Some(8usize) { if let Some(v14) = Some(Some(true)) { let _ = D(8);
    let _ = (2u8, P { a: D(7), b: 7, c: D(17) }); }
    let _ = P { a: D(6), b: 6, c: D(16) }; } } let v16 = |v15: u8| { let mut v17: i32 = 4; 8u8 }; let _ = v16(0u8); let _ = v16(7); a1 } else { true }) { return "yy"; } let _ = Vec::<u8>::new(); Vec::<&'static str>::new() });
    ""
}
fn f2(a0: (u8, D)) -> Vec<u8> {
    pick(!true, ({ let mut v25: Vec<u8> = Vec::new(); v25.push(3u8); v25 }), Vec::<u8>::new())
}
fn f3(a0: Vec<D>, a1: usize, a2: &'static str) -> Option<E> {
    Some(E::A(D(6)))
}
fn f4() -> usize {
    let mut v37: Vec<P> = (match (match E::B(4u8, false) { E::A(v32) => (match None::<Vec<u8>> { Some(v35) => Some(D(5)), None => Some(D(6)) }), E::B(v33, v34) if v34 => None::<D>, _ => Some(D(4)) }) { Some(v36) => pick(true, Vec::<P>::new(), Vec::<P>::new()), None => Vec::<P>::new() });
    3usize
}
fn f5(a0: D) -> D {
    mk(risk(0u8))
}
fn main() {
    show!("f0"); let _ = f0((if false { for v6 in 0..4u8 { let _ = Vec::<D>::new();
if false { continue }     for v7 in 0..2u8 { let mut v8: i32 = 8;
    let v9: i32 = v8; } } D(2) } else { D(6) }));
    show!("f0"); let _ = f0(mk(2u8));
    show!("f0"); let _ = f0(pick(true, D(7), D(3)));
    show!("f0"); let _ = f0(mk(5u8));
    show!("f1"); let _ = f1((match Some(2u8) { Some(v19) => Some(7u8), None => None::<u8> }), true, D(6));
    show!("f1"); let _ = f1((Some(2u8)).map(|v20| v20), true, D(8));
    show!("f1"); let _ = f1((match Some(2) { Some(v21) => Some(2u8), None => Some(8u8) }), true, D(6));
    show!("f1"); let _ = f1(({ for v22 in 0..4u8 { let mut v23: u8 = 6u8;
    let mut v24: &'static str = "x"; } let _ = P { a: D(3), b: 3, c: D(13) }; Some(1u8) }), true, D(2));
    show!("f2"); let _ = f2((8u8, D(5)));
    show!("f2"); let _ = f2(app(|_| (1u8, D(0)), 2u8));
    show!("f2"); let _ = f2(pick(true, (0u8, D(3)), (1u8, D(4))));
    show!("f2"); let _ = f2((8u8, D(0)));
    show!("f3"); let _ = f3((if false { let v26: Option<D> = Some(D(4)); Vec::<D>::new() } else { Vec::<D>::new() }), 3usize, "x");
    show!("f3"); let _ = f3(app(|_| Vec::<D>::new(), 6u8), (match None::<Option<D>> { Some(v27) => 0usize, None => 2usize }), "yy");
    show!("f3"); let _ = f3((if true { Vec::<D>::new() } else { for v28 in 0..3u8 { show!("");
    let v29: P = P { a: D(3), b: 3, c: D(13) }; } let v30: Option<Option<D>> = None::<Option<D>>; Vec::<D>::new() }), 4usize, "yy");
    show!("f3"); let _ = f3(({ let mut v31: Vec<D> = Vec::new(); v31.push(D(4)); v31 }), ((0usize + 4usize) % 60), "x");
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(D(2u8));
    show!("f5"); let _ = f5((P { a: D(8), b: 8, c: D(18) }).a);
    show!("f5"); let _ = f5(mk(2u8));
    show!("f5"); let _ = f5((if false { if false { let v38: Option<bool> = Some(true);
    let _ = D(8); } D(6) } else { for v39 in 0..4u8 { let mut v40: Vec<P> = Vec::<P>::new();
if true { break }     let _ = None::<u8>; } D(0) }));
}

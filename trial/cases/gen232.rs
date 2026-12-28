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
fn f0(a0: P, a1: Option<i32>) -> Option<i32> {
    a1
}
fn f1(a0: Option<bool>) -> bool {
    show!(1u8);
    let v2 = |v1: u8| { show!(p("")); for v3 in 0..4u8 { let mut v8: D = (match E::B(v1, (match Some(D(3)) { Some(v4) => true, None => true })) { E::A(v5) => mk((v3 * 1u8 % 20)), E::B(v6, v7) if v7 => pick(v7, mk(v6), mk(7u8)), _ => pick(((0usize) < (3usize)), mk(4u8), D(0u8)) });
    let mut v15: (Option<bool>, i32) = pick(app(|_| (true || true), 6u8), ({ for v9 in 0..2u8 { let mut v10: u8 = v9;
    let mut v14: ((usize, i32), i32) = pick(((match E::C { E::A(v11) => 6, E::B(v12, v13) if v13 => 7, _ => 2 }) == (once(|| 4))), ((4usize, 5), 6), ((7usize, 8), 7)); } (Some(false), 3) }), (Some(true), 1)); } D(3) }; let _ = v2(0u8); let _ = v2(8);
    false
}
fn f2(a0: usize, a1: bool) -> Vec<P> {
    show!(once(|| app(|_| pick(false, 0, 0), 4u8)));
    Vec::<P>::new()
}
fn f3(a0: &'static str, a1: P) -> Option<D> {
    show!(({ ({ let _ = D(({ let mut v36: D = (match (match (Some(E::B(1, false)))? { E::A(v24) => (match Some(6u8) { Some(v27) => Some(P { a: D(7), b: 7, c: D(17) }), None => Some(P { a: D(6), b: 6, c: D(16) }) }), E::B(v25, v26) if v26 => ({ None::<P> }), _ => once(|| Some(P { a: D(3), b: 3, c: D(13) })) }) { Some(v28) => (if ({ let _ = (match Some((match Some(P { a: D(7), b: 7, c: D(17) }) { Some(v29) => 2u8, None => 8u8 })) { Some(v30) => ({ E::A(D(2)) }), None => E::A((match E::A(D(3)) { E::A(v31) => v31, E::B(v32, v33) if v33 => D(8), _ => D(3) })) }); false }) { show!(5usize); D(5) } else { let v35 = |v34: u8| { 2u8 }; let _ = v35(5u8); let _ = v35(0); D(7) }), None => D(6) }); 2u8 })); if true { return None::<D>; } 0u8 }) }));
    Some(D(5))
}
fn f4(a0: (bool, u8), a1: u8) -> usize {
    (((7 as usize) + (match Some(D(5)) { Some(v40) => 3usize, None => 1usize })) % 60)
}
fn f5(a0: usize) -> P {
    P { c: (P { a: D(6), b: 6, c: D(16) }).a, b: 2u8, a: D(2) }
}
fn main() {
    show!("f0"); let _ = f0(P { c: D(7), b: 8u8, a: D(2) }, Some(4));
    show!("f0"); let _ = f0(P { c: D(7), b: 0u8, a: D(8) }, Some(3));
    show!("f0"); let _ = f0(P { c: D(1), b: 1u8, a: D(6) }, Some(2));
    show!("f0"); let _ = f0(P { c: D(6), b: 6u8, a: D(4) }, Some(7));
    show!("f1"); let _ = f1((match E::B(4, false) { E::A(v16) => None::<bool>, E::B(v17, v18) if v18 => Some(false), _ => Some(false) }));
    show!("f1"); let _ = f1(once(|| Some(false)));
    show!("f1"); let _ = f1(None::<bool>);
    show!("f1"); let _ = f1(Some(false));
    show!("f2"); let _ = f2((3 as usize), (if true { let _ = Vec::<D>::new(); show!("x"); false } else { true }));
    show!("f2"); let _ = f2(app(|_| 2usize, 2u8), (4 == 7));
    show!("f2"); let _ = f2(("yy").len(), (match Some(D(2)) { Some(v19) => true, None => false }));
    show!("f2"); let _ = f2(({ for v20 in 0..4u8 { let mut v21: Vec<i32> = Vec::<i32>::new();
    for v22 in 0..2u8 { let _ = D(5);
    let mut v23: D = D(6); } } 7usize }), true);
    show!("f3"); let _ = f3("x", pick(true, P { a: D(6), b: 6, c: D(16) }, P { a: D(8), b: 8, c: D(18) }));
    show!("f3"); let _ = f3(p("x"), (match None::<&'static str> { Some(v37) => P { a: D(6), b: 6, c: D(16) }, None => P { a: D(7), b: 7, c: D(17) } }));
    show!("f3"); let _ = f3(p("x"), ({ let mut v38: &'static str = "x"; let mut v39: (&'static str, Vec<&'static str>) = ("", Vec::<&'static str>::new()); P { a: D(7), b: 7, c: D(17) } }));
    show!("f3"); let _ = f3(p("yy"), pick(false, P { a: D(6), b: 6, c: D(16) }, P { a: D(6), b: 6, c: D(16) }));
    show!("f4"); let _ = f4((false, 4u8), 7u8);
    show!("f4"); let _ = f4((match None::<D> { Some(v41) => (true, 7u8), None => (true, 6u8) }), 3u8);
    show!("f4"); let _ = f4((match Some(8) { Some(v42) => (true, 0u8), None => (false, 3u8) }), 6u8);
    show!("f4"); let _ = f4((false, 6u8), 4u8);
    show!("f5"); let _ = f5(((8usize + 5usize) % 60));
    show!("f5"); let _ = f5(({ let mut v43: D = D(0); let mut v44: D = D(2); 6usize }));
    show!("f5"); let _ = f5(({ let v45: Option<Vec<D>> = None::<Vec<D>>; let mut v46: usize = 5usize; 0usize }));
    show!("f5"); let _ = f5(7usize);
}

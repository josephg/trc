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
fn f0() -> Vec<D> {
    if let Some(v7) = (if (if false { let mut v2: Vec<Option<P>> = ({ let mut v1: Vec<Option<P>> = Vec::new(); v1.push(once(|| None::<P>)); v1 }); if (match Some(3) { Some(v3) => (6 == v3), None => ({ v2 = Vec::<Option<P>>::new(); false }) }) { for v4 in 0..3u8 { let mut v5: E = E::B(4, false);
    let v6: (D, i32) = (D(5), 6); }
    let _ = (D(5), E::C); } else { show!("yy"); } true } else { false }) { Some(2usize) } else { Some(4usize) }) { let v8: Vec<E> = Vec::<E>::new(); }
    Vec::<D>::new()
}
fn f1(a0: bool, a1: D) -> D {
    a1
}
fn f2(a0: D, a1: i32) -> bool {
    if ({ for v16 in 0..3u8 { let _ = P { c: mk((P { a: D(4), b: 4, c: D(14) }).b), b: (if app(|_| true, 7u8) { 6u8 } else { 7u8 }), a: D(2) };
if true { break }     show!(8u8); } false }) { let mut v17: D = D(4);
    let v18: Option<u8> = Some(7u8); }
    false
}
fn f3(a0: Option<D>, a1: Vec<i32>) -> Option<usize> {
    ((Some(Some(0u8)))?).map(|v30| pick(false, 8usize, 0usize))
}
fn f4(a0: i32, a1: E) -> Option<&'static str> {
    let _ = (((Some(Some(4u8)))?).map(|v38| risk(4u8))).map(|v37| app(|_| false, 5u8));
    None::<&'static str>
}
fn f5() -> (usize, E) {
    once(|| (if true { let mut v42: Option<Option<u8>> = None::<Option<u8>>; (1usize, E::C) } else { for v43 in 0..2u8 { let v44: u8 = 1u8;
    let _ = Vec::<D>::new(); } (3usize, E::B(1, false)) }))
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(app(|_| false, 1u8), D(2u8));
    show!("f1"); let _ = f1((match None::<u8> { Some(v9) => true, None => false }), D(2));
    show!("f1"); let _ = f1((match E::A(D(6)) { E::A(v10) => true, E::B(v11, v12) if v12 => v12, _ => true }), D(7));
    show!("f1"); let _ = f1(!false, (match E::B(4, false) { E::A(v13) => D(7), E::B(v14, v15) if v15 => D(5), _ => D(0) }));
    show!("f2"); let _ = f2(({ if true { let mut v19: bool = true;
    let mut v20: Option<bool> = Some(false); } let _ = P { a: D(8), b: 8, c: D(18) }; D(4) }), 6);
    show!("f2"); let _ = f2((if true { show!(0usize); D(1) } else { for v21 in 0..2u8 { let _ = Some(true);
    for v22 in 0..2u8 { let v23: (P, &'static str) = (P { a: D(3), b: 3, c: D(13) }, "x");
if true { break } } } D(2) }), 6);
    show!("f2"); let _ = f2((match E::C { E::A(v24) => D(4), E::B(v25, v26) if v26 => D(4), _ => D(2) }), 0);
    show!("f2"); let _ = f2((match E::A(D(0)) { E::A(v27) => D(8), E::B(v28, v29) if v29 => D(6), _ => D(8) }), 7);
    show!("f3"); let _ = f3(Some(D(1)), ({ let mut v31: Vec<i32> = Vec::new(); v31.push(1); v31 }));
    show!("f3"); let _ = f3(pick(false, Some(D(4)), None::<D>), Vec::<i32>::new());
    show!("f3"); let _ = f3(None::<D>, ({ let v33 = |v32: u8| { let mut v34: u8 = v32; for v35 in 0..4u8 { show!(true);
    let _ = D(4); } D(0) }; let _ = v33(4u8); let _ = v33(3); Vec::<i32>::new() }));
    show!("f3"); let _ = f3(Some(D(7)), ({ let mut v36: Vec<i32> = Vec::new(); v36.push(8); v36 }));
    show!("f4"); let _ = f4((match None::<Option<P>> { Some(v39) => 7, None => 5 }), E::C);
    show!("f4"); let _ = f4(((8 + 6) % 60), E::C);
    show!("f4"); let _ = f4(app(|_| 5, 3u8), ({ let mut v40: Option<u8> = Some(7u8); let v41: D = D(5); E::C }));
    show!("f4"); let _ = f4((8 * 5 % 20), E::B(4, false));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

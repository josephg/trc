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
fn f0(a0: u8) -> Vec<D> {
    (match (if false { let _ = D(3); if true { return Vec::<D>::new(); } E::B(1, false) } else { let mut v1: u8 = 0u8; E::A(D(3)) }) { E::A(v2) => Vec::<D>::new(), E::B(v3, v4) if v4 => Vec::<D>::new(), _ => Vec::<D>::new() })
}
fn f1(a0: D, a1: E) -> (u8, u8) {
    pick(false, (2u8, 3u8), (6u8, 3u8))
}
fn f2(a0: E) -> D {
    mk(0u8)
}
fn f3(a0: (P, &'static str)) -> D {
    let mut v25: P = P { c: D((P { a: D(8), b: 8, c: D(18) }).b), b: (0 as u8), a: f2((if true { if ({ for v14 in 0..2u8 { if let Some(v15) = Some(Some("yy")) { let mut v16: D = D(1);
    let mut v17: Option<(D, i32)> = Some((D(3), 1)); }
    if true { if true { let mut v18: Option<(D, D)> = Some((D(5), D(8)));
    let v19: D = D(1); }
    if let Some(v20) = None::<bool> { let mut v21: E = E::C;
    show!(3u8); } } else { let _ = D(7); } } true }) { return D(8); } let v22: Vec<Option<bool>> = Vec::<Option<bool>>::new(); E::B(4, false) } else { let v23: bool = true; if let Some(v24) = Some(P { a: D(5), b: 5, c: D(15) }) { show!(7u8); } E::C })) };
    D(3)
}
fn f4() -> (E, u8) {
    for v26 in 0..3u8 { let mut v27: D = D(v26);
if ({ if (((4u8 + 0u8) % 60) < v26) { v27 = v27;
    let v28: u8 = v26; } else {  } true }) { continue }     let v29: i32 = 2; }
    (E::C, 3u8)
}
fn f5() -> Option<D> {
    show!(once(|| app(|_| 2u8, 4u8)));
    show!((pick(true, p("yy"), ({ let mut v30: ((bool, usize), bool) = ({ ((true, 2usize), true) }); "" }))).len());
    None::<D>
}
fn main() {
    show!("f0"); let _ = f0(((6u8 + 8u8) % 60));
    show!("f0"); let _ = f0(((8u8 + 0u8) % 60));
    show!("f0"); let _ = f0(((2u8) * 5u8 % 20));
    show!("f0"); let _ = f0((Some(D(1))).more());
    show!("f1"); let _ = f1(mk(1u8), E::B(4, false));
    show!("f1"); let _ = f1(mk(3u8), pick(false, E::C, E::C));
    show!("f1"); let _ = f1(mk(5u8), pick(false, E::B(7, true), E::B(7, true)));
    show!("f1"); let _ = f1((match E::B(7, true) { E::A(v5) => D(2), E::B(v6, v7) if v7 => D(3), _ => D(6) }), E::B(4, false));
    show!("f2"); let _ = f2((match E::B(1, false) { E::A(v8) => E::B(4, false), E::B(v9, v10) if v10 => E::C, _ => E::C }));
    show!("f2"); let _ = f2(E::B(5u8, false));
    show!("f2"); let _ = f2((match Some(5usize) { Some(v11) => E::A(D(3)), None => E::B(7, true) }));
    show!("f2"); let _ = f2(({ for v12 in 0..4u8 { let mut v13: bool = true;
    let _ = Some(2u8); } let _ = E::A(D(0)); E::B(1, false) }));
    show!("f3"); let _ = f3((P { a: D(4), b: 4, c: D(14) }, ""));
    show!("f3"); let _ = f3((P { a: D(7), b: 7, c: D(17) }, "yy"));
    show!("f3"); let _ = f3((P { a: D(3), b: 3, c: D(13) }, "x"));
    show!("f3"); let _ = f3((P { a: D(5), b: 5, c: D(15) }, ""));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

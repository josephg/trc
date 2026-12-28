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
fn f0(a0: u8, a1: bool) -> u8 {
    let _ = once(|| ((4 < 5), E::A(D(3))));
    if a1 { return (D(8)).get(); }
    for v1 in 0..3u8 { let mut v2: bool = a1; }
    5u8
}
fn f1(a0: E, a1: (E, u8)) -> i32 {
    if ((pick(true, 7usize, 2usize)) < ({ 2usize })) { let v5: E = a0;
    if let Some(v6) = Some(Vec::<bool>::new()) { show!(1usize); } } else { let mut v7: Option<D> = None::<D>; }
    4
}
fn f2(a0: &'static str, a1: D, a2: D) -> D {
    D(((6u8) * 8u8 % 20))
}
fn f3() -> Option<u8> {
    let _ = once(|| (if ({ true }) { show!(p("")); let mut v19: Vec<Vec<P>> = Vec::<Vec<P>>::new(); (P { a: D(1), b: 1, c: D(11) }, P { a: D(4), b: 4, c: D(14) }) } else { let mut v20: Option<P> = Some(P { a: D(6), b: 6, c: D(16) }); (P { a: D(2), b: 2, c: D(12) }, P { a: D(2), b: 2, c: D(12) }) }));
    Some(8u8)
}
fn f4() -> Vec<D> {
    ({ let mut v21: Vec<D> = Vec::new(); v21.push((P { a: D(3), b: 3, c: D(13) }).c); v21 })
}
fn f5(a0: bool, a1: D) -> usize {
    let mut v23: i32 = pick(a0, (((8 + 5) % 60) * 6 % 20), ((({ for v22 in 0..4u8 { show!(v22); } 6 }) + 6) % 60));
    0usize
}
fn main() {
    show!("f0"); let _ = f0(({ let mut v3: D = D(6); show!(8); 8u8 }), false);
    show!("f0"); let _ = f0((match None::<u8> { Some(v4) => v4, None => 5u8 }), true);
    show!("f0"); let _ = f0(({ 3u8 }), !true);
    show!("f0"); let _ = f0(((8u8 + 7u8) % 60), true);
    show!("f1"); let _ = f1(E::B(0u8, true), (E::B(4, false), 3u8));
    show!("f1"); let _ = f1(E::B(3u8, true), (E::C, 5u8));
    show!("f1"); let _ = f1(({ E::B(4, false) }), (E::B(7, true), 6u8));
    show!("f1"); let _ = f1((if false { if false { let mut v8: bool = true;
    if false { let v10 = |v9: u8| { D(5) }; let _ = v10(6u8); let _ = v10(2);
    let _ = D(5); } } else { show!(6u8); } let v12 = |v11: u8| { show!(1); 7u8 }; let _ = v12(0u8); let _ = v12(3); E::B(7, true) } else { let v14 = |v13: u8| { show!(v13); let v15: i32 = 8; v13 }; let _ = v14(3u8); let _ = v14(5); E::B(4, false) }), (E::A(D(3)), 0u8));
    show!("f2"); let _ = f2((match E::A(D(6)) { E::A(v16) => "yy", E::B(v17, v18) if v18 => "x", _ => "yy" }), D(0), D(7));
    show!("f2"); let _ = f2(({ "" }), D(7), D(6));
    show!("f2"); let _ = f2(p("yy"), mk(7u8), D(1));
    show!("f2"); let _ = f2(pick(true, "x", "x"), D(6), D(8));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((true && false), D(3));
    show!("f5"); let _ = f5(({ let _ = Vec::<P>::new(); true }), D(5));
    show!("f5"); let _ = f5((if false { false } else { if true { let mut v24: Option<Vec<E>> = None::<Vec<E>>; } let mut v25: usize = 2usize; false }), D(0));
    show!("f5"); let _ = f5(((1u8) < (5u8)), D(6));
}

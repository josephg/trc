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
fn f0() -> D {
    if ((7usize) < (2usize)) { let mut v1: E = E::A(D(4u8));
    v1 = v1; }
    D(2)
}
fn f1(a0: E, a1: E) -> D {
    for v2 in 0..2u8 { let mut v3: u8 = v2; }
    D(5)
}
fn f2(a0: bool) -> i32 {
    show!(((0 + 5) % 60));
    (if false { show!(0u8); let mut v6: bool = false; 6 } else { let mut v7: bool = a0; show!(3u8); 7 })
}
fn f3(a0: P, a1: D) -> i32 {
    if let Some(v12) = Some(({ let v11: Vec<(P, bool)> = ({ let mut v10: Vec<(P, bool)> = Vec::new(); v10.push(pick(once(|| true), pick(false, (P { a: D(7), b: 7, c: D(17) }, false), (P { a: D(3), b: 3, c: D(13) }, true)), (a0, false))); v10 }); 5u8 })) { show!(8u8); }
    let mut v13: &'static str = p("yy");
    if let Some(v14) = ({ Some(E::C) }) { let _ = a1;
    show!((match (if (match Some(Vec::<&'static str>::new()) { Some(v15) => false, None => false }) { if (true && true) { return p(7); } let mut v16: bool = true; v14 } else { let _ = Vec::<usize>::new(); E::C }) { E::A(v17) => 3usize, E::B(v18, v19) if v19 => 6usize, _ => 6usize })); }
    2
}
fn f4() -> &'static str {
    let _ = (match E::A(D(6)) { E::A(v20) => (0u8, E::A(D(0))), E::B(v21, v22) if v22 => (8u8, E::B(4, false)), _ => (2u8, E::C) });
    "yy"
}
fn f5() -> &'static str {
    once(|| (if false { let _ = Vec::<&'static str>::new(); "" } else { let v23: D = D(4); if false { let _ = P { a: D(3), b: 3, c: D(13) }; } else { show!(1u8); } "" }))
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(E::B(2u8, false), E::C);
    show!("f1"); let _ = f1((match Some(5u8) { Some(v4) => E::B(4, false), None => E::B(4, false) }), E::B(7, true));
    show!("f1"); let _ = f1(once(|| E::A(D(3))), once(|| E::B(1, false)));
    show!("f1"); let _ = f1(E::A(D(8)), (match Some(Vec::<E>::new()) { Some(v5) => E::A(D(6)), None => E::B(1, false) }));
    show!("f2"); let _ = f2(({ let mut v8: u8 = 3u8; let mut v9: P = P { a: D(5), b: 5, c: D(15) }; false }));
    show!("f2"); let _ = f2(!true);
    show!("f2"); let _ = f2((false && false));
    show!("f2"); let _ = f2(!false);
    show!("f3"); let _ = f3(P { c: D(0), b: 7u8, a: D(1) }, D(5));
    show!("f3"); let _ = f3(P { c: D(7), b: 5u8, a: D(5) }, D(7));
    show!("f3"); let _ = f3(P { c: D(4), b: 4u8, a: D(3) }, D(8));
    show!("f3"); let _ = f3((if true { let _ = E::C; P { a: D(7), b: 7, c: D(17) } } else { P { a: D(7), b: 7, c: D(17) } }), D(1));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

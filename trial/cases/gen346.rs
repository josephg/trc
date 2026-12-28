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
    let v4: E = E::B(7u8, pick((match E::C { E::A(v1) => true, E::B(v2, v3) if v3 => v3, _ => true }), !false, once(|| true)));
    (P { a: D(7), b: 7, c: D(17) }).c
}
fn f1(a0: &'static str, a1: P, a2: Vec<bool>) -> usize {
    let v6 = |v5: u8| { v5 }; let _ = v6(4u8); let _ = v6(6);
    for v7 in 0..2u8 { let mut v8: Option<u8> = Some((v7 * 8u8 % 20));
    for v9 in 0..4u8 { show!((if ((once(|| true)) || (match None::<D> { Some(v10) => true, None => false })) { v8 = v8; 5usize } else { let v11: Option<D> = None::<D>; let _ = D(1); 8usize }));
    let mut v12: (usize, Option<P>) = (8usize, None::<P>); } }
    3usize
}
fn f2() -> &'static str {
    let mut v17: usize = p(pick(({ let _ = Some((match Some(Some(P { a: D(1), b: 1, c: D(11) })) { Some(v13) => P { a: D(2), b: 2, c: D(12) }, None => (match E::C { E::A(v14) => P { a: D(7), b: 7, c: D(17) }, E::B(v15, v16) if v16 => P { a: D(3), b: 3, c: D(13) }, _ => P { a: D(4), b: 4, c: D(14) } }) })); false }), 4usize, 6usize));
    "x"
}
fn f3(a0: bool, a1: i32) -> D {
    if (if (true && a0) { once(|| false) } else { a0 }) { for v18 in 0..2u8 { show!(v18); }
    if a0 { return D(0u8); } }
    D(({ let mut v19: E = E::B(4, false); 7u8 }))
}
fn f4(a0: usize, a1: &'static str, a2: i32) -> bool {
    (match E::A(D(1)) { E::A(v29) => !true, E::B(v30, v31) if v31 => true, _ => false })
}
fn f5(a0: D, a1: bool, a2: D) -> (u8, &'static str) {
    let mut v36: D = ({ if let Some(v34) = (match None::<i32> { Some(v33) => None::<P>, None => Some(P { a: D(3), b: 3, c: D(13) }) }) { let v35: Option<D> = None::<D>;
    let _ = Some(0usize); } let _ = P { a: D(4), b: 4, c: D(14) }; a2 });
    (6u8, "x")
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(p("x"), P { c: D(1), b: 1u8, a: D(3) }, Vec::<bool>::new());
    show!("f1"); let _ = f1((if false { if true { let _ = D(6);
    let _ = (D(1), false); } let _ = P { a: D(0), b: 0, c: D(10) }; "x" } else { "yy" }), P { a: D(5), b: 5, c: D(15) }, Vec::<bool>::new());
    show!("f1"); let _ = f1(p("yy"), P { c: D(0), b: 6u8, a: D(0) }, Vec::<bool>::new());
    show!("f1"); let _ = f1("x", P { c: D(4), b: 8u8, a: D(3) }, Vec::<bool>::new());
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((match E::C { E::A(v20) => false, E::B(v21, v22) if v22 => v22, _ => false }), 1);
    show!("f3"); let _ = f3((match E::C { E::A(v23) => true, E::B(v24, v25) if v25 => true, _ => true }), 6);
    show!("f3"); let _ = f3((match E::B(7, true) { E::A(v26) => true, E::B(v27, v28) if v28 => v28, _ => false }), 4);
    show!("f3"); let _ = f3((true && true), 2);
    show!("f4"); let _ = f4((match None::<D> { Some(v32) => 3usize, None => 6usize }), "yy", 2);
    show!("f4"); let _ = f4(("x").len(), app(|_| "", 5u8), 3);
    show!("f4"); let _ = f4(app(|_| 1usize, 4u8), f2(), 5);
    show!("f4"); let _ = f4(({ 6usize }), p("x"), 4);
    show!("f5"); let _ = f5((if true { D(7) } else { D(8) }), false, D(0));
    show!("f5"); let _ = f5((if true { D(1) } else { let mut v37: Vec<Option<P>> = Vec::<Option<P>>::new(); show!(1); D(6) }), true, D(4));
    show!("f5"); let _ = f5(D(6u8), (if true { show!("yy"); true } else { true }), D(2));
    show!("f5"); let _ = f5(f3(true, 6), false, D(7));
}

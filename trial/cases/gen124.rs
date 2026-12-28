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
fn f0(a0: u8, a1: P) -> Option<u8> {
    Some((match E::C { E::A(v1) => a0, E::B(v2, v3) if v3 => v2, _ => 2u8 }))
}
fn f1(a0: E, a1: (bool, i32)) -> bool {
    (if true { let mut v4: (u8, P) = (4u8, P { a: D(5), b: 5, c: D(15) }); false } else { let v5: usize = 8usize; true })
}
fn f2(a0: bool) -> D {
    let v7: bool = (((p(3usize) + 5usize) % 60) == ({ let v6: D = D(0u8); let _ = Vec::<u8>::new(); 3usize }));
    D(7)
}
fn f3(a0: P, a1: bool) -> D {
    let mut v15: &'static str = pick(({ let v14: Option<u8> = f0(pick(a1, 8u8, 2u8), P { c: app(|_| D(1), 8u8), b: (match E::C { E::A(v11) => 4u8, E::B(v12, v13) if v13 => v12, _ => 7u8 }), a: D(1u8) }); a1 }), p(""), p("yy"));
    if ((match E::A(D(0)) { E::A(v16) => 5usize, E::B(v17, v18) if v18 => 8usize, _ => 0usize }) < ({ if once(|| a1) { return (match E::B(7, true) { E::A(v19) => v19, E::B(v20, v21) if v21 => D(3), _ => D(1) }); } 5usize })) { if a1 { return mk(3u8); }
    for v22 in 0..4u8 { show!(pick(a1, ({ a1 }), ((7u8) < (4u8))));
    v15 = v15; } }
    if a1 { if ((pick(false, true, a1)) || (pick(true, a1, true))) { if let Some(v23) = None::<u8> { let mut v24: Vec<D> = Vec::<D>::new();
    if a1 { return D(2); } }
    v15 = "x"; }
    for v25 in 0..2u8 { if let Some(v26) = Some(1u8) { v15 = v15;
    let v28 = |v27: u8| { let v29: P = P { a: D(5), b: 5, c: D(15) }; ("yy", "x") }; let _ = v28(4u8); let _ = v28(1); }
if true { continue }     v15 = "yy"; } }
    D(3)
}
fn f4(a0: P, a1: Option<D>) -> i32 {
    for v33 in 0..2u8 { if true { show!(false); }
if true { break }     let _ = E::B(4, false); }
    8
}
fn f5(a0: bool) -> u8 {
    app(|_| risk(4u8), 6u8)
}
fn main() {
    show!("f0"); let _ = f0(((8u8 + 5u8) % 60), P { a: D(4), b: 4, c: D(14) });
    show!("f0"); let _ = f0(p(2u8), P { c: D(3), b: 1u8, a: D(7) });
    show!("f0"); let _ = f0(((6u8 + 8u8) % 60), P { a: D(3), b: 3, c: D(13) });
    show!("f0"); let _ = f0((if true { 8u8 } else { let _ = ("yy", P { a: D(4), b: 4, c: D(14) }); 3u8 }), P { a: D(1), b: 1, c: D(11) });
    show!("f1"); let _ = f1(E::A(D(4)), app(|_| (false, 2), 4u8));
    show!("f1"); let _ = f1((if true { E::A(D(6)) } else { E::C }), (false, 0));
    show!("f1"); let _ = f1(E::A(D(4)), (true, 2));
    show!("f1"); let _ = f1(E::B(4, false), (false, 4));
    show!("f2"); let _ = f2(((3usize) == (2usize)));
    show!("f2"); let _ = f2(true);
    show!("f2"); let _ = f2(!true);
    show!("f2"); let _ = f2((match E::A(D(0)) { E::A(v8) => true, E::B(v9, v10) if v10 => true, _ => true }));
    show!("f3"); let _ = f3(P { a: D(3), b: 3, c: D(13) }, f1(E::C, (true, 7)));
    show!("f3"); let _ = f3(({ P { a: D(1), b: 1, c: D(11) } }), (match E::A(D(6)) { E::A(v30) => false, E::B(v31, v32) if v32 => false, _ => false }));
    show!("f3"); let _ = f3(P { c: D(4), b: 7u8, a: D(4) }, true);
    show!("f3"); let _ = f3(P { c: D(4), b: 0u8, a: D(6) }, true);
    show!("f4"); let _ = f4(P { c: D(2), b: 7u8, a: D(4) }, Some(D(0)));
    show!("f4"); let _ = f4(P { c: D(7), b: 2u8, a: D(7) }, Some(D(7)));
    show!("f4"); let _ = f4(P { c: D(1), b: 5u8, a: D(6) }, None::<D>);
    show!("f4"); let _ = f4(P { c: D(4), b: 6u8, a: D(5) }, None::<D>);
    show!("f5"); let _ = f5((true || true));
    show!("f5"); let _ = f5((true || false));
    show!("f5"); let _ = f5(((0u8) < (5u8)));
    show!("f5"); let _ = f5((false && true));
}

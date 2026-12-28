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
fn f0(a0: &'static str) -> usize {
    let mut v1: P = P { c: mk(((3u8) * 7u8 % 20)), b: app(|_| risk(8u8), 5u8), a: mk(0u8) };
    (match ({ E::B(1, false) }) { E::A(v2) => 1usize, E::B(v3, v4) if v4 => 0usize, _ => 6usize })
}
fn f1(a0: Option<D>, a1: Option<E>, a2: &'static str) -> D {
    if let Some(v11) = Some(({ let mut v10: Vec<u8> = Vec::new(); v10.push(3u8); v10 })) { let mut v12: D = D((mk(5u8)).eat());
    let _ = (7, D(5)); }
    D(0)
}
fn f2(a0: bool) -> E {
    for v20 in 0..3u8 { let _ = E::A(D(0));
if false { break }     let mut v21: u8 = v20; }
    E::A(D(3))
}
fn f3(a0: bool, a1: Option<usize>, a2: bool) -> &'static str {
    show!((if a2 { p("yy") } else { let _ = pick(a0, (D(3), P { a: D(4), b: 4, c: D(14) }), (D(7), P { a: D(1), b: 1, c: D(11) })); "yy" }));
    ""
}
fn f4(a0: &'static str, a1: Option<&'static str>) -> usize {
    let v34: D = mk((match (if true { let mut v28: i32 = 0; let v30 = |v29: u8| { P { a: D(0), b: 0, c: D(10) } }; let _ = v30(3u8); let _ = v30(2); E::B(7, true) } else { show!(8u8); let _ = None::<usize>; E::B(7, true) }) { E::A(v31) => 8u8, E::B(v32, v33) if v33 => 5u8, _ => 7u8 }));
    6usize
}
fn f5(a0: E, a1: D) -> bool {
    let mut v42: D = (match Some((7u8, P { a: D(5), b: 5, c: D(15) })) { Some(v36) => (match (Some(7u8)).map(|v37| v37) { Some(v38) => (match E::A(D(0)) { E::A(v39) => D(8), E::B(v40, v41) if v41 => a1, _ => D(2) }), None => D(7) }), None => D(2) });
    false
}
fn main() {
    show!("f0"); let _ = f0(p("x"));
    show!("f0"); let _ = f0(pick(true, "x", "yy"));
    show!("f0"); let _ = f0(({ for v5 in 0..3u8 { for v6 in 0..3u8 { let mut v7: P = P { a: D(0), b: 0, c: D(10) };
    let mut v8: u8 = 8u8; }
if false { break }     let mut v9: E = E::A(D(6)); } show!(6usize); "x" }));
    show!("f0"); let _ = f0(p("x"));
    show!("f1"); let _ = f1(app(|_| None::<D>, 8u8), (match E::B(4, false) { E::A(v13) => Some(E::C), E::B(v14, v15) if v15 => None::<E>, _ => Some(E::A(D(3))) }), "x");
    show!("f1"); let _ = f1(Some(D(7)), ({ None::<E> }), "");
    show!("f1"); let _ = f1(Some(D(7)), (match E::B(4, false) { E::A(v16) => None::<E>, E::B(v17, v18) if v18 => Some(E::B(4, false)), _ => Some(E::A(D(6))) }), "x");
    show!("f1"); let _ = f1(Some(D(1)), (match Some(E::B(7, true)) { Some(v19) => None::<E>, None => Some(E::C) }), "yy");
    show!("f2"); let _ = f2(true);
    show!("f2"); let _ = f2((match E::A(D(3)) { E::A(v22) => true, E::B(v23, v24) if v24 => true, _ => false }));
    show!("f2"); let _ = f2(!false);
    show!("f2"); let _ = f2(false);
    show!("f3"); let _ = f3((match E::A(D(0)) { E::A(v25) => true, E::B(v26, v27) if v27 => false, _ => true }), None::<usize>, false);
    show!("f3"); let _ = f3(false, None::<usize>, true);
    show!("f3"); let _ = f3((true && true), Some(6usize), true);
    show!("f3"); let _ = f3((0 == 8), None::<usize>, false);
    show!("f4"); let _ = f4(p("yy"), None::<&'static str>);
    show!("f4"); let _ = f4(p("yy"), Some("yy"));
    show!("f4"); let _ = f4(p(""), Some(""));
    show!("f4"); let _ = f4(({ if false { let _ = Vec::<D>::new();
    let mut v35: (usize, bool) = (2usize, false); } "x" }), Some("x"));
    show!("f5"); let _ = f5(E::A(D(2)), app(|_| D(2), 4u8));
    show!("f5"); let _ = f5((match Some(Some(5u8)) { Some(v43) => E::C, None => E::A(D(3)) }), D(1));
    show!("f5"); let _ = f5(E::B(2u8, false), D(1));
    show!("f5"); let _ = f5(E::B(3u8, true), D(2));
}

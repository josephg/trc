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
fn f0(a0: (u8, D), a1: bool, a2: E) -> P {
    let v2 = |v1: u8| { 2usize }; let _ = v2(0u8); let _ = v2(8);
    let _ = (P { c: app(|_| D(6), 1u8), b: app(|_| 3u8, 0u8), a: app(|_| D(3), 6u8) }, P { a: D(3), b: 3, c: D(13) });
    let v11: usize = (app(|_| ({ show!(((once(|| 0)) as usize)); show!(!({ let mut v3: u8 = risk(app(|_| (4 as u8), 0u8)); let _ = (match E::B(((4usize) as u8), a1) { E::A(v4) => D(({ v3 })), E::B(v5, v6) if v6 => (match (if a1 { Some(Vec::<u8>::new()) } else { Some(Vec::<u8>::new()) }) { Some(v7) => (match E::B(7, true) { E::A(v8) => D(4), E::B(v9, v10) if v10 => D(7), _ => D(7) }), None => mk(v5) }), _ => D(v3) }); ({ true }) })); "" }), 0u8)).len();
    P { a: D(8), b: 8, c: D(18) }
}
fn f1() -> bool {
    app(|_| false, 0u8)
}
fn f2(a0: E, a1: u8) -> usize {
    show!((({ let _ = ({ let mut v15: Vec<P> = Vec::new(); v15.push(P { c: mk(7u8), b: ((6u8 + a1) % 60), a: mk(5u8) }); v15 }); p(6) }) < (app(|_| 2, 7u8))));
    show!(a1);
    let mut v16: usize = pick(!(true || false), 8usize, ({ ((6usize) * 4usize % 20) }));
    let mut v25: bool = pick((if app(|_| false, 4u8) { if ((1usize) < (0usize)) { return ((1usize) * 2usize % 20); } (if false { let v17: (D, D) = (D(a1), mk(a1)); true } else { true }) } else { pick(true, true, true) }), pick(!true, (match a0 { E::A(v18) => false, E::B(v19, v20) if v20 => false, _ => false }), (match E::C { E::A(v21) => false, E::B(v22, v23) if v23 => v23, _ => true })), (if f1() { if true { return 0usize; } false } else { let v24: D = D(3); false }));
    8usize
}
fn f3(a0: usize) -> u8 {
    (match (match None::<&'static str> { Some(v27) => E::B(4, false), None => E::B(1, false) }) { E::A(v28) => 3u8, E::B(v29, v30) if v30 => v29, _ => 8u8 })
}
fn f4(a0: Vec<P>, a1: (&'static str, bool), a2: D) -> bool {
    let mut v38: u8 = (match E::B(((5u8 + 3u8) % 60), true) { E::A(v35) => 4u8, E::B(v36, v37) if v37 => 3u8, _ => 7u8 });
    true
}
fn f5(a0: Vec<bool>) -> Vec<P> {
    once(|| app(|_| Vec::<P>::new(), 6u8))
}
fn main() {
    show!("f0"); let _ = f0((5u8, D(2)), true, E::C);
    show!("f0"); let _ = f0((0u8, D(2)), true, E::C);
    show!("f0"); let _ = f0((4u8, D(2)), ({ let _ = (3u8, ""); false }), E::B(7, true));
    show!("f0"); let _ = f0((match E::B(7, true) { E::A(v12) => (1u8, D(7)), E::B(v13, v14) if v14 => (6u8, D(2)), _ => (4u8, D(0)) }), true, E::B(4, false));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(once(|| E::C), (D(6)).eat());
    show!("f2"); let _ = f2(({ E::B(7, true) }), ((3u8) * 3u8 % 20));
    show!("f2"); let _ = f2(E::B(3u8, false), 4u8);
    show!("f2"); let _ = f2(({ let _ = D(4); let mut v26: &'static str = "yy"; E::B(1, false) }), 4u8);
    show!("f3"); let _ = f3((match None::<D> { Some(v31) => 7usize, None => 2usize }));
    show!("f3"); let _ = f3(({ 1usize }));
    show!("f3"); let _ = f3((match E::A(D(6)) { E::A(v32) => 1usize, E::B(v33, v34) if v34 => 1usize, _ => 8usize }));
    show!("f3"); let _ = f3(pick(true, 0usize, 7usize));
    show!("f4"); let _ = f4(({ let v39: E = E::C; Vec::<P>::new() }), ("yy", true), D(4));
    show!("f4"); let _ = f4((match E::B(1, false) { E::A(v40) => Vec::<P>::new(), E::B(v41, v42) if v42 => Vec::<P>::new(), _ => Vec::<P>::new() }), ("x", true), D(1));
    show!("f4"); let _ = f4((match None::<P> { Some(v43) => Vec::<P>::new(), None => Vec::<P>::new() }), ("yy", false), D(5));
    show!("f4"); let _ = f4(({ let mut v44: Vec<P> = Vec::new(); v44.push(P { a: D(5), b: 5, c: D(15) }); v44 }), (match Some(("yy", D(1))) { Some(v45) => ("yy", true), None => ("x", true) }), D(1));
    show!("f5"); let _ = f5(({ let mut v46: Vec<bool> = Vec::new(); v46.push(true); v46 }));
    show!("f5"); let _ = f5(Vec::<bool>::new());
    show!("f5"); let _ = f5(({ Vec::<bool>::new() }));
    show!("f5"); let _ = f5(({ let mut v47: Vec<bool> = Vec::new(); v47.push(true); v47 }));
}

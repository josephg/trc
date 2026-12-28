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
fn f0(a0: bool) -> D {
    let _ = ({ let mut v1: Vec<&'static str> = Vec::new(); v1.push(app(|_| (match E::B(1, false) { E::A(v2) => "yy", E::B(v3, v4) if v4 => "", _ => "x" }), 1u8)); v1 });
    for v5 in 0..2u8 { let _ = D(pick(((7usize) < (3usize)), 6u8, v5)); }
    D(1)
}
fn f1(a0: P) -> (i32, bool) {
    let _ = (Some(6u8)).map(|v8| ((3u8) < v8));
    let v9: bool = once(|| ((5usize) < (2usize)));
    show!(((app(|_| (match Some(6usize) { Some(v10) => v10, None => 6usize }), 2u8)) as i32));
    let v11: usize = (p("yy")).len();
    let mut v15: Option<Vec<D>> = pick(v9, (match E::B(5u8, true) { E::A(v12) => pick(false, Some(Vec::<D>::new()), Some(Vec::<D>::new())), E::B(v13, v14) if v14 => once(|| Some(Vec::<D>::new())), _ => Some(Vec::<D>::new()) }), pick(true, ({ Some(Vec::<D>::new()) }), Some(Vec::<D>::new())));
    if (((3u8) * 1u8 % 20) == (if true { let _ = (match (Some(1u8)).map(|v16| 1u8) { Some(v17) => D(3), None => D(3) }); let v18: Option<P> = None::<P>; 8u8 } else { 8u8 })) {  } else { let mut v19: u8 = 6u8; }
    (7, false)
}
fn f2(a0: i32, a1: i32, a2: u8) -> i32 {
    let mut v23: &'static str = p("");
    if (match Some(E::C) { Some(v24) => false, None => true }) { return a0; }
    let v30: Vec<D> = ({ let mut v25: Vec<D> = Vec::new(); v25.push((match (if false { E::A(D(6)) } else { let mut v26: u8 = 0u8; let _ = E::C; E::A(D(3)) }) { E::A(v27) => D(5), E::B(v28, v29) if v29 => D(4), _ => D(4) })); v25 });
    a0
}
fn f3(a0: &'static str) -> P {
    (if (false && true) { show!(false); let mut v31: usize = 4usize; P { a: D(4), b: 4, c: D(14) } } else { let v33 = |v32: u8| { D(6) }; let _ = v33(4u8); let _ = v33(7); let mut v34: P = P { a: D(6), b: 6, c: D(16) }; v34 })
}
fn f4() -> u8 {
    let mut v38: u8 = ({ show!(({ ((app(|_| false, 2u8)) && ((8usize) < (8usize))) })); (pick(true, P { a: D(4), b: 4, c: D(14) }, P { a: D(1), b: 1, c: D(11) })).b });
    show!(8);
    show!(({ "yy" }).len());
    let _ = (match ({ let v39: bool = pick(((false && true) || ((4usize) < (4usize))), (7 < 0), once(|| (false || true))); if ({ true }) { return 8u8; } Some("yy") }) { Some(v40) => D(0), None => D(4) });
    5u8
}
fn f5() -> (bool, bool) {
    (match Some((0, E::A(D(6)))) { Some(v41) => (true, false), None => (false, true) })
}
fn main() {
    show!("f0"); let _ = f0(({ false }));
    show!("f0"); let _ = f0((if true { false } else { let mut v6: (D, D) = (D(5), D(6)); false }));
    show!("f0"); let _ = f0(pick(false, false, true));
    show!("f0"); let _ = f0((match None::<u8> { Some(v7) => true, None => true }));
    show!("f1"); let _ = f1((match E::B(7, true) { E::A(v20) => P { a: D(3), b: 3, c: D(13) }, E::B(v21, v22) if v22 => P { a: D(8), b: 8, c: D(18) }, _ => P { a: D(1), b: 1, c: D(11) } }));
    show!("f1"); let _ = f1(P { a: D(3), b: 3, c: D(13) });
    show!("f1"); let _ = f1(P { c: D(1), b: 7u8, a: D(1) });
    show!("f1"); let _ = f1(once(|| P { a: D(1), b: 1, c: D(11) }));
    show!("f2"); let _ = f2(2, 6, 7u8);
    show!("f2"); let _ = f2(p(5), 3, 0u8);
    show!("f2"); let _ = f2(((2 + 8) % 60), 3, 0u8);
    show!("f2"); let _ = f2(((5 + 1) % 60), 3, 1u8);
    show!("f3"); let _ = f3(({ "yy" }));
    show!("f3"); let _ = f3((if true { let mut v35: (Option<&'static str>, D) = (Some("x"), D(4)); let _ = None::<bool>; "" } else { let mut v36: D = D(0); "" }));
    show!("f3"); let _ = f3("x");
    show!("f3"); let _ = f3((match Some(P { a: D(4), b: 4, c: D(14) }) { Some(v37) => "yy", None => "x" }));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

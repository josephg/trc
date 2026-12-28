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
fn f0(a0: Option<usize>, a1: D, a2: u8) -> u8 {
    let mut v6: (D, u8) = app(|_| (if (match E::A(D(3)) { E::A(v1) => false, E::B(v2, v3) if v3 => false, _ => false }) { let v5: (u8, u8) = (if ((match Some(false) { Some(v4) => 3u8, None => a2 }) == (5u8)) { let _ = Vec::<i32>::new(); (3u8, 1u8) } else { let _ = E::B(4, false); (8u8, 8u8) }); (D(5), 0u8) } else { (D(1), 6u8) }), 1u8);
    a2
}
fn f1(a0: Option<&'static str>, a1: D, a2: (D, D)) -> Option<u8> {
    Some(2u8)
}
fn f2(a0: D) -> D {
    let _ = app(|_| (if false { show!(once(|| size(D(7u8)))); Some(0u8) } else { show!(7u8); Some(0u8) }).map(|v16| 4usize), 1u8);
    D(2)
}
fn f3(a0: P, a1: &'static str, a2: Vec<usize>) -> bool {
    pick(!true, (true || false), true)
}
fn f4(a0: Vec<usize>, a1: (P, E)) -> Option<u8> {
    let _ = P { c: (if (true && false) { let mut v26: (u8, &'static str) = (risk(once(|| 2u8)), "yy"); let mut v27: u8 = 8u8; D(2) } else { D(4) }), b: 0u8, a: D(3) };
    None::<u8>
}
fn f5(a0: usize, a1: u8, a2: bool) -> Option<E> {
    for v32 in 0..2u8 { let v39: Option<D> = pick(a2, (match app(|_| E::C, 4u8) { E::A(v33) => Some(D(6)), E::B(v34, v35) if v35 => Some(D(6)), _ => (match E::C { E::A(v36) => Some(D(6)), E::B(v37, v38) if v38 => None::<D>, _ => Some(D(2)) }) }), Some(D(0)));
if a2 { continue }     show!(0u8); }
    Some(E::A(D(3)))
}
fn main() {
    show!("f0"); let _ = f0((Some(2u8)).map(|v7| 6usize), D(0), 7u8);
    show!("f0"); let _ = f0(Some(7usize), D(6u8), 4u8);
    show!("f0"); let _ = f0(Some(1usize), (match E::C { E::A(v8) => D(3), E::B(v9, v10) if v10 => D(6), _ => D(6) }), 3u8);
    show!("f0"); let _ = f0(app(|_| Some(3usize), 5u8), D(1u8), 3u8);
    show!("f1"); let _ = f1(({ let _ = E::A(D(6)); let _ = (P { a: D(8), b: 8, c: D(18) }, D(2)); None::<&'static str> }), D(2), (D(5), D(8)));
    show!("f1"); let _ = f1((match E::B(1, false) { E::A(v11) => Some("x"), E::B(v12, v13) if v13 => Some("yy"), _ => None::<&'static str> }), D(7), (D(7), D(1)));
    show!("f1"); let _ = f1(Some(""), ({ D(4) }), (D(3), D(1)));
    show!("f1"); let _ = f1((if true { show!(1u8); Some("x") } else { let v14: D = D(3); let mut v15: bool = true; None::<&'static str> }), D(3), (D(7), D(7)));
    show!("f2"); let _ = f2(D(3u8));
    show!("f2"); let _ = f2(mk(6u8));
    show!("f2"); let _ = f2((match E::B(1, false) { E::A(v17) => D(8), E::B(v18, v19) if v19 => D(8), _ => D(6) }));
    show!("f2"); let _ = f2(pick(false, D(3), D(4)));
    show!("f3"); let _ = f3(({ P { a: D(1), b: 1, c: D(11) } }), (match E::C { E::A(v20) => "yy", E::B(v21, v22) if v22 => "", _ => "" }), Vec::<usize>::new());
    show!("f3"); let _ = f3(P { c: D(6), b: 5u8, a: D(8) }, "yy", Vec::<usize>::new());
    show!("f3"); let _ = f3(P { a: D(5), b: 5, c: D(15) }, (match E::A(D(0)) { E::A(v23) => "", E::B(v24, v25) if v25 => "yy", _ => "yy" }), Vec::<usize>::new());
    show!("f3"); let _ = f3(P { a: D(7), b: 7, c: D(17) }, p("x"), Vec::<usize>::new());
    show!("f4"); let _ = f4((if false { let _ = Vec::<&'static str>::new(); Vec::<usize>::new() } else { let _ = Vec::<D>::new(); show!(8usize); Vec::<usize>::new() }), (P { a: D(7), b: 7, c: D(17) }, E::C));
    show!("f4"); let _ = f4(({ let mut v28: Vec<usize> = Vec::new(); v28.push(7usize); v28 }), ({ let mut v29: P = P { a: D(4), b: 4, c: D(14) }; (P { a: D(8), b: 8, c: D(18) }, E::A(D(0))) }));
    show!("f4"); let _ = f4(({ let mut v30: Vec<usize> = Vec::new(); v30.push(7usize); v30 }), (P { a: D(2), b: 2, c: D(12) }, E::A(D(0))));
    show!("f4"); let _ = f4(({ let v31: Vec<i32> = Vec::<i32>::new(); Vec::<usize>::new() }), (P { a: D(0), b: 0, c: D(10) }, E::C));
    show!("f5"); let _ = f5((match Some(2usize) { Some(v40) => 7usize, None => 0usize }), 2u8, true);
    show!("f5"); let _ = f5((match E::C { E::A(v41) => 4usize, E::B(v42, v43) if v43 => 8usize, _ => 1usize }), 8u8, true);
    show!("f5"); let _ = f5(({ let mut v44: E = E::B(7, true); let _ = E::A(D(6)); 5usize }), 8u8, false);
    show!("f5"); let _ = f5(once(|| 4usize), ((0u8 + 4u8) % 60), true);
}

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
fn f0(a0: Vec<D>) -> &'static str {
    let v5: (usize, &'static str) = (((if true { let _ = (match E::A((P { a: D(0), b: 0, c: D(10) }).a) { E::A(v1) => (D(1), true), E::B(v2, v3) if v3 => (D(7), false), _ => (D(1), true) }); let mut v4: E = E::B(4, false); 1 } else { 7 }) as usize), "");
    ""
}
fn f1(a0: Vec<D>, a1: &'static str) -> usize {
    ({ let v12: usize = (match E::C { E::A(v9) => 1usize, E::B(v10, v11) if v11 => 6usize, _ => 2usize }); v12 })
}
fn f2(a0: i32, a1: bool, a2: i32) -> &'static str {
    let _ = app(|_| ({ let mut v17: Vec<P> = Vec::new(); v17.push(P { a: D(5), b: 5, c: D(15) }); v17 }), 4u8);
    let v19 = |v18: u8| { let mut v22: (Option<u8>, u8) = (match pick(true, (if a1 { let mut v20: i32 = a0; let _ = E::A(D(5)); Some(3usize) } else { Some(5usize) }), Some(0usize)) { Some(v21) => (Some(2u8), 5u8), None => (None::<u8>, 4u8) }); 5 }; let _ = v19(5u8); let _ = v19(7);
    "yy"
}
fn f3(a0: P, a1: u8) -> D {
    pick((0 < 8), D(3), D(0))
}
fn f4() -> u8 {
    if ((!true) && false) { if let Some(v23) = None::<bool> { if v23 { return 7u8; }
    let _ = Some("yy"); }
    let v24: bool = false; }
    0u8
}
fn f5() -> D {
    let v26 = |v25: u8| { (match Some(v25) { Some(v27) => once(|| Vec::<P>::new()), None => (match Some(3) { Some(v28) => Vec::<P>::new(), None => Vec::<P>::new() }) }) }; let _ = v26(7u8); let _ = v26(6);
    (match (match E::A(D(6)) { E::A(v29) => Some(E::C), E::B(v30, v31) if v31 => None::<E>, _ => Some(E::A(D(6))) }) { Some(v32) => D(7), None => D(5) })
}
fn main() {
    show!("f0"); let _ = f0(({ let mut v6: Vec<D> = Vec::new(); v6.push(D(0)); v6 }));
    show!("f0"); let _ = f0(({ let mut v7: Vec<D> = Vec::new(); v7.push(D(0)); v7 }));
    show!("f0"); let _ = f0(app(|_| Vec::<D>::new(), 3u8));
    show!("f0"); let _ = f0(({ let mut v8: Vec<D> = Vec::new(); v8.push(D(1)); v8 }));
    show!("f1"); let _ = f1(({ let mut v13: Vec<D> = Vec::new(); v13.push(D(2)); v13 }), p("yy"));
    show!("f1"); let _ = f1(({ let mut v14: Vec<D> = Vec::new(); v14.push(D(2)); v14 }), f0(Vec::<D>::new()));
    show!("f1"); let _ = f1(({ let mut v15: Vec<D> = Vec::new(); v15.push(D(5)); v15 }), p(""));
    show!("f1"); let _ = f1((if true { let _ = D(8); Vec::<D>::new() } else { for v16 in 0..4u8 { let _ = E::C; } let _ = Some(8u8); Vec::<D>::new() }), "yy");
    show!("f2"); let _ = f2(p(6), ((0usize) < (1usize)), 1);
    show!("f2"); let _ = f2(((6u8) as i32), ({ false }), 6);
    show!("f2"); let _ = f2(6, ((6u8) < (2u8)), 1);
    show!("f2"); let _ = f2(pick(false, 3, 5), false, 8);
    show!("f3"); let _ = f3(P { c: D(4), b: 5u8, a: D(8) }, 0u8);
    show!("f3"); let _ = f3(P { a: D(3), b: 3, c: D(13) }, ((3u8) * 3u8 % 20));
    show!("f3"); let _ = f3(pick(true, P { a: D(2), b: 2, c: D(12) }, P { a: D(6), b: 6, c: D(16) }), 4u8);
    show!("f3"); let _ = f3(P { c: D(8), b: 6u8, a: D(0) }, 7u8);
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

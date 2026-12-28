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
fn f0(a0: E, a1: P, a2: u8) -> (i32, D) {
    let mut v1: usize = (5 as usize);
    let _ = Some(({ let _ = (match ({ let _ = Vec::<P>::new(); Some(None::<&'static str>) }) { Some(v2) => (E::B(7, true), D(1)), None => (E::B(1, false), D(3)) }); D(6) }));
    (4, D(5))
}
fn f1(a0: P) -> Option<D> {
    for v6 in 0..4u8 { let mut v9: (Option<u8>, Vec<&'static str>) = (if !((4u8) < v6) { (None::<u8>, pick(false, Vec::<&'static str>::new(), Vec::<&'static str>::new())) } else { let v8 = |v7: u8| { None::<i32> }; let _ = v8(5u8); let _ = v8(8); (Some(1u8), Vec::<&'static str>::new()) });
    show!(2usize); }
    Some(D(2))
}
fn f2(a0: Vec<D>, a1: P, a2: u8) -> (i32, P) {
    pick(once(|| false), (0, P { a: D(5), b: 5, c: D(15) }), (7, P { a: D(8), b: 8, c: D(18) }))
}
fn f3(a0: usize, a1: (&'static str, bool)) -> (P, D) {
    once(|| (P { a: D(3), b: 3, c: D(13) }, D(7)))
}
fn f4(a0: bool, a1: D, a2: (&'static str, D)) -> P {
    (if false { let v22: Option<u8> = Some(4u8); P { a: D(7), b: 7, c: D(17) } } else { let v23: E = E::B(7, true); let _ = Vec::<i32>::new(); P { a: D(5), b: 5, c: D(15) } })
}
fn f5(a0: usize) -> Option<P> {
    show!((P { c: (match E::A(D(0)) { E::A(v28) => D(8), E::B(v29, v30) if v30 => D(5), _ => D(7) }), b: (match None::<(usize, u8)> { Some(v31) => 0u8, None => 3u8 }), a: (Some(D(1)))? }).b);
    (match None::<Vec<u8>> { Some(v32) => None::<P>, None => Some(P { a: D(6), b: 6, c: D(16) }) })
}
fn main() {
    show!("f0"); let _ = f0((if false { let mut v3: u8 = 2u8; E::B(4, false) } else { E::A(D(3)) }), P { a: D(6), b: 6, c: D(16) }, 7u8);
    show!("f0"); let _ = f0(({ for v4 in 0..2u8 { let mut v5: Option<&'static str> = None::<&'static str>; } show!(7u8); E::C }), P { a: D(2), b: 2, c: D(12) }, 2u8);
    show!("f0"); let _ = f0((if false { E::B(1, false) } else { E::C }), P { a: D(1), b: 1, c: D(11) }, 7u8);
    show!("f0"); let _ = f0(E::B(6u8, false), P { a: D(5), b: 5, c: D(15) }, 6u8);
    show!("f1"); let _ = f1((match Some(0usize) { Some(v10) => P { a: D(5), b: 5, c: D(15) }, None => P { a: D(7), b: 7, c: D(17) } }));
    show!("f1"); let _ = f1(P { c: D(2), b: 2u8, a: D(1) });
    show!("f1"); let _ = f1((match E::B(7, true) { E::A(v11) => P { a: D(1), b: 1, c: D(11) }, E::B(v12, v13) if v13 => P { a: D(6), b: 6, c: D(16) }, _ => P { a: D(5), b: 5, c: D(15) } }));
    show!("f1"); let _ = f1(P { a: D(0), b: 0, c: D(10) });
    show!("f2"); let _ = f2(Vec::<D>::new(), (match E::B(7, true) { E::A(v14) => P { a: D(0), b: 0, c: D(10) }, E::B(v15, v16) if v16 => P { a: D(0), b: 0, c: D(10) }, _ => P { a: D(2), b: 2, c: D(12) } }), 0u8);
    show!("f2"); let _ = f2(({ Vec::<D>::new() }), P { a: D(4), b: 4, c: D(14) }, 6u8);
    show!("f2"); let _ = f2(({ let mut v17: Vec<D> = Vec::new(); v17.push(D(5)); v17 }), P { c: D(7), b: 2u8, a: D(4) }, 7u8);
    show!("f2"); let _ = f2((match E::C { E::A(v18) => Vec::<D>::new(), E::B(v19, v20) if v20 => Vec::<D>::new(), _ => Vec::<D>::new() }), P { a: D(0), b: 0, c: D(10) }, 1u8);
    show!("f3"); let _ = f3(pick(true, 3usize, 5usize), ("", false));
    show!("f3"); let _ = f3(4usize, ("x", true));
    show!("f3"); let _ = f3(((1u8) as usize), (if true { let mut v21: u8 = 1u8; ("x", false) } else { ("x", true) }));
    show!("f3"); let _ = f3(pick(false, 1usize, 2usize), ("", true));
    show!("f4"); let _ = f4(false, (match Some(D(5)) { Some(v24) => D(5), None => D(5) }), ("yy", D(8)));
    show!("f4"); let _ = f4((false || false), D(4), ("yy", D(8)));
    show!("f4"); let _ = f4((match E::A(D(0)) { E::A(v25) => true, E::B(v26, v27) if v27 => false, _ => true }), D(3), ("yy", D(7)));
    show!("f4"); let _ = f4(app(|_| true, 5u8), D(1u8), ("", D(0)));
    show!("f5"); let _ = f5(pick(true, 6usize, 0usize));
    show!("f5"); let _ = f5(((7usize) * 1usize % 20));
    show!("f5"); let _ = f5(p(8usize));
    show!("f5"); let _ = f5((if true { let v33: ((&'static str, D), P) = (("yy", D(2)), P { a: D(4), b: 4, c: D(14) }); 5usize } else { 8usize }));
}

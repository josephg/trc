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
fn f0(a0: E, a1: bool) -> i32 {
    let _ = ({ let mut v1: Vec<D> = Vec::new(); v1.push(D(risk(4u8))); v1 });
    let _ = (match pick(((7u8) < (7u8)), (match a0 { E::A(v2) => Some((D(8), false)), E::B(v3, v4) if v4 => Some((D(7), true)), _ => Some((D(7), false)) }), app(|_| Some((D(4), false)), 1u8)) { Some(v5) => pick(((4usize) < (1usize)), Vec::<&'static str>::new(), Vec::<&'static str>::new()), None => Vec::<&'static str>::new() });
    8
}
fn f1(a0: Option<usize>, a1: D, a2: E) -> D {
    let v20: Option<P> = Some(P { c: (match a2 { E::A(v17) => D(6), E::B(v18, v19) if v19 => D(6), _ => D(4) }), b: 8u8, a: a1 });
    D(2)
}
fn f2() -> &'static str {
    (if true { let _ = E::A(D(6)); let mut v22: i32 = 3; "x" } else { "x" })
}
fn f3(a0: Vec<P>, a1: (&'static str, D)) -> E {
    E::B(({ if let Some(v23) = Some("") { let mut v24: Option<&'static str> = Some("yy");
    let mut v25: Option<Option<E>> = None::<Option<E>>; } 8u8 }), true)
}
fn f4() -> usize {
    show!((p("yy")).len());
    let _ = ({ let mut v30: Vec<bool> = Vec::new(); v30.push((match None::<usize> { Some(v31) => false, None => true })); v30 });
    app(|_| ((6usize + 4usize) % 60), 1u8)
}
fn f5(a0: E) -> &'static str {
    let mut v32: Option<Option<bool>> = once(|| Some(Some(false)));
    "yy"
}
fn main() {
    show!("f0"); let _ = f0(E::A(D(3)), (match E::B(7, true) { E::A(v6) => true, E::B(v7, v8) if v8 => v8, _ => false }));
    show!("f0"); let _ = f0(E::A(D(2)), !false);
    show!("f0"); let _ = f0(E::A(D(0)), (0 < 7));
    show!("f0"); let _ = f0(E::B(1, false), (if false { let v9: u8 = 4u8; false } else { let v11 = |v10: u8| { let v13 = |v12: u8| { let _ = (4u8, E::B(4, false)); let v14: P = P { a: D(3), b: 3, c: D(13) }; (6u8, P { a: D(4), b: 4, c: D(14) }) }; let _ = v13(4u8); let _ = v13(2); if true { if false { let v15: u8 = 8u8;
    let mut v16: Vec<usize> = Vec::<usize>::new(); }
    if false {  } } else { if false { show!(2u8); } } Vec::<P>::new() }; let _ = v11(8u8); let _ = v11(3); true }));
    show!("f1"); let _ = f1(Some(3usize), ({ let _ = None::<D>; D(0) }), E::B(4, false));
    show!("f1"); let _ = f1(Some(5usize), (match Some(D(6)) { Some(v21) => D(1), None => D(6) }), E::B(7, true));
    show!("f1"); let _ = f1(Some(2usize), D(8u8), E::B(7, true));
    show!("f1"); let _ = f1(Some(0usize), (P { a: D(0), b: 0, c: D(10) }).c, E::B(1, false));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(Vec::<P>::new(), (match None::<(usize, P)> { Some(v26) => ("x", D(5)), None => ("yy", D(2)) }));
    show!("f3"); let _ = f3(({ let mut v27: Vec<P> = Vec::new(); v27.push(P { a: D(1), b: 1, c: D(11) }); v27 }), ("yy", D(4)));
    show!("f3"); let _ = f3(({ let mut v28: Vec<P> = Vec::new(); v28.push(P { a: D(8), b: 8, c: D(18) }); v28 }), ("x", D(3)));
    show!("f3"); let _ = f3(({ let mut v29: Vec<P> = Vec::new(); v29.push(P { a: D(2), b: 2, c: D(12) }); v29 }), ("x", D(6)));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(({ for v33 in 0..2u8 { let mut v34: (&'static str, bool) = ("x", false);
    let mut v35: u8 = 0u8; } E::A(D(6)) }));
    show!("f5"); let _ = f5((match Some(Vec::<P>::new()) { Some(v36) => E::A(D(0)), None => E::A(D(3)) }));
    show!("f5"); let _ = f5(({ let mut v37: P = P { a: D(7), b: 7, c: D(17) }; E::A(D(6)) }));
    show!("f5"); let _ = f5(once(|| E::A(D(0))));
}

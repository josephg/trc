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
fn f0(a0: D, a1: bool) -> (&'static str, &'static str) {
    let v1: bool = ((((2u8) as usize) * 0usize % 20) < (8usize));
    ("", "x")
}
fn f1(a0: D, a1: bool, a2: u8) -> u8 {
    let v10: (E, (u8, P)) = app(|_| ((match Some(false) { Some(v9) => E::B(4, false), None => E::A(D(3)) }), (0u8, P { a: D(5), b: 5, c: D(15) })), 0u8);
    4u8
}
fn f2(a0: &'static str, a1: (u8, D)) -> i32 {
    let mut v28: Option<bool> = Some((if (true || true) { let v15 = |v14: u8| { ({ let mut v16: Vec<usize> = Vec::new(); v16.push(({ let v26: (i32, Vec<D>) = ({ show!((({ let v18: D = (match Some((0usize, E::C)) { Some(v17) => mk(v14), None => mk(v14) }); v14 }) as i32)); ({ let mut v19: ((&'static str, E), P) = (("x", E::A(D(0))), P { a: D(7), b: 7, c: D(17) }); let v21 = |v20: u8| { for v22 in 0..2u8 { let _ = Some(({ ((1usize) as i32) }));
    let mut v25: D = (if true { show!(risk(risk((if true { show!(v22); v14 } else { v14 })))); let v24 = |v23: u8| { D(0) }; let _ = v24(5u8); let _ = v24(3); P { a: D(3), b: 3, c: D(13) } } else { P { a: D(4), b: 4, c: D(14) } }).c; } 2usize }; let _ = v21(5u8); let _ = v21(3); (1, Vec::<D>::new()) }) }); 0usize })); v16 }) }; let _ = v15(6u8); let _ = v15(6); if let Some(v27) = None::<D> { let _ = E::C;
    let _ = E::A(D(0)); } true } else { true }));
    2
}
fn f3(a0: Vec<D>, a1: P) -> usize {
    if false { return ({ let mut v32: P = a1; 6usize }); }
    let v34 = |v33: u8| { if ({ false }) { let mut v35: D = D(6);
    show!(true); } if true { let mut v36: E = E::B(4, false);
    let mut v37: D = D(2); } false }; let _ = v34(0u8); let _ = v34(0);
    4usize
}
fn f4(a0: bool, a1: u8) -> usize {
    if a0 { let mut v39: u8 = 1u8; } else { let v40: u8 = 6u8; }
    3usize
}
fn f5(a0: D) -> usize {
    app(|_| ("").len(), 4u8)
}
fn main() {
    show!("f0"); let _ = f0((match Some(2usize) { Some(v2) => D(1), None => D(5) }), true);
    show!("f0"); let _ = f0(mk(1u8), ({ true }));
    show!("f0"); let _ = f0((match E::A(D(6)) { E::A(v3) => D(4), E::B(v4, v5) if v5 => D(1), _ => D(3) }), true);
    show!("f0"); let _ = f0((match E::C { E::A(v6) => D(5), E::B(v7, v8) if v8 => D(0), _ => D(0) }), true);
    show!("f1"); let _ = f1(app(|_| D(4), 4u8), pick(false, true, false), 8u8);
    show!("f1"); let _ = f1(mk(8u8), (3 < 5), 3u8);
    show!("f1"); let _ = f1((match E::A(D(0)) { E::A(v11) => D(2), E::B(v12, v13) if v13 => D(1), _ => D(0) }), false, 5u8);
    show!("f1"); let _ = f1(mk(3u8), (false || true), 7u8);
    show!("f2"); let _ = f2((match Some(E::C) { Some(v29) => "", None => "" }), (3u8, D(8)));
    show!("f2"); let _ = f2(pick(false, "yy", "x"), (2u8, D(0)));
    show!("f2"); let _ = f2((match Some(E::B(7, true)) { Some(v30) => "yy", None => "" }), (6u8, D(7)));
    show!("f2"); let _ = f2(p("yy"), (match Some((E::B(4, false), D(8))) { Some(v31) => (7u8, D(5)), None => (0u8, D(3)) }));
    show!("f3"); let _ = f3(Vec::<D>::new(), P { a: D(2), b: 2, c: D(12) });
    show!("f3"); let _ = f3(pick(true, Vec::<D>::new(), Vec::<D>::new()), P { a: D(2), b: 2, c: D(12) });
    show!("f3"); let _ = f3(({ let mut v38: Vec<D> = Vec::new(); v38.push(D(4)); v38 }), P { c: D(3), b: 2u8, a: D(7) });
    show!("f3"); let _ = f3((if true { let _ = (6u8, true); Vec::<D>::new() } else { Vec::<D>::new() }), P { a: D(0), b: 0, c: D(10) });
    show!("f4"); let _ = f4(true, 1u8);
    show!("f4"); let _ = f4(app(|_| true, 2u8), (P { a: D(3), b: 3, c: D(13) }).b);
    show!("f4"); let _ = f4(!true, ((7u8) * 5u8 % 20));
    show!("f4"); let _ = f4(!true, p(3u8));
    show!("f5"); let _ = f5(mk(1u8));
    show!("f5"); let _ = f5(mk(5u8));
    show!("f5"); let _ = f5(app(|_| D(1), 1u8));
    show!("f5"); let _ = f5((if true { for v41 in 0..2u8 { let mut v42: Option<D> = None::<D>;
    show!(false); } D(7) } else { show!(4u8); D(1) }));
}

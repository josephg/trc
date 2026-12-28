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
fn f0(a0: D, a1: (u8, bool), a2: Option<P>) -> E {
    let _ = (((if true { let _ = P { a: D(0), b: 0, c: D(10) }; let v2 = |v1: u8| { if false { show!("");
    show!(2u8); } else {  } let v3: u8 = v1; Vec::<u8>::new() }; let _ = v2(3u8); let _ = v2(6); 7usize } else { for v4 in 0..4u8 { let v5: (usize, D) = (6usize, D(2)); } 2usize }) * 6usize % 20), "");
    E::A(D(6))
}
fn f1() -> Vec<E> {
    let mut v10: &'static str = ({ let v6: D = D(8u8); (match E::C { E::A(v7) => "x", E::B(v8, v9) if v9 => "", _ => "yy" }) });
    if pick(pick(true, false, true), pick(false, false, false), false) { if true { let _ = Vec::<bool>::new();
    show!(7usize); }
    let v12 = |v11: u8| { Vec::<D>::new() }; let _ = v12(1u8); let _ = v12(5); } else { v10 = "x"; }
    Vec::<E>::new()
}
fn f2(a0: Option<i32>, a1: P, a2: i32) -> bool {
    !(true || false)
}
fn f3(a0: i32, a1: (bool, i32), a2: Option<D>) -> usize {
    (((7usize + 3usize) % 60) * 1usize % 20)
}
fn f4(a0: &'static str) -> Option<D> {
    Some(mk(3u8))
}
fn f5(a0: Option<D>, a1: (usize, E)) -> Vec<bool> {
    let v25: i32 = (({ let _ = ({ once(|| P { c: D(4), b: 5u8, a: D(1) }) }); if once(|| (if true { for v18 in 0..3u8 { let mut v19: u8 = 4u8;
    let v21 = |v20: u8| { let v23 = |v22: u8| { let _ = E::B(7, true); D(6) }; let _ = v23(3u8); let _ = v23(0); 5usize }; let _ = v21(1u8); let _ = v21(6); } true } else { let _ = (D(6), 8u8); true })) { if false { let mut v24: Vec<(bool, u8)> = Vec::<(bool, u8)>::new(); }
    if true { return Vec::<bool>::new(); } } 2 }) * 6 % 20);
    Vec::<bool>::new()
}
fn main() {
    show!("f0"); let _ = f0(D(8u8), (4u8, true), Some(P { a: D(2), b: 2, c: D(12) }));
    show!("f0"); let _ = f0(mk(6u8), pick(false, (8u8, false), (5u8, false)), None::<P>);
    show!("f0"); let _ = f0(mk(6u8), ({ (1u8, true) }), Some(P { a: D(3), b: 3, c: D(13) }));
    show!("f0"); let _ = f0(mk(5u8), (8u8, false), Some(P { a: D(6), b: 6, c: D(16) }));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(Some(3), P { c: D(2), b: 5u8, a: D(5) }, 1);
    show!("f2"); let _ = f2((Some(5u8)).map(|v13| 8), P { a: D(1), b: 1, c: D(11) }, 2);
    show!("f2"); let _ = f2(pick(false, Some(3), Some(6)), P { a: D(5), b: 5, c: D(15) }, 0);
    show!("f2"); let _ = f2(Some(2), P { c: D(4), b: 7u8, a: D(5) }, 1);
    show!("f3"); let _ = f3((match E::B(4, false) { E::A(v14) => 4, E::B(v15, v16) if v16 => 8, _ => 6 }), (true, 2), Some(D(2)));
    show!("f3"); let _ = f3((if false { let mut v17: u8 = 2u8; 4 } else { show!(1); 5 }), (true, 2), None::<D>);
    show!("f3"); let _ = f3(3, (false, 6), Some(D(1)));
    show!("f3"); let _ = f3(5, pick(true, (false, 7), (false, 6)), Some(D(4)));
    show!("f4"); let _ = f4(({ let _ = P { a: D(5), b: 5, c: D(15) }; show!("yy"); "yy" }));
    show!("f4"); let _ = f4(p(""));
    show!("f4"); let _ = f4(p(""));
    show!("f4"); let _ = f4(app(|_| "", 7u8));
    show!("f5"); let _ = f5(({ let v27 = |v26: u8| { show!(5u8); show!(true); 3u8 }; let _ = v27(8u8); let _ = v27(8); Some(D(1)) }), (4usize, E::A(D(6))));
    show!("f5"); let _ = f5(Some(D(5)), (2usize, E::B(4, false)));
    show!("f5"); let _ = f5(Some(D(5)), (4usize, E::B(7, true)));
    show!("f5"); let _ = f5(None::<D>, once(|| (5usize, E::A(D(6)))));
}

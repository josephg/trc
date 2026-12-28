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
fn f0(a0: P) -> u8 {
    ({ 6u8 })
}
fn f1(a0: Vec<P>) -> u8 {
    5u8
}
fn f2(a0: usize) -> P {
    (match ({ show!("yy"); let mut v6: Vec<(&'static str, E)> = Vec::<(&'static str, E)>::new(); E::A(D(3)) }) { E::A(v7) => P { a: D(2), b: 2, c: D(12) }, E::B(v8, v9) if v9 => P { a: D(4), b: 4, c: D(14) }, _ => P { a: D(5), b: 5, c: D(15) } })
}
fn f3(a0: i32, a1: E) -> (u8, P) {
    let _ = ({ let mut v13: Vec<&'static str> = Vec::new(); v13.push((match Some(D(4)) { Some(v14) => p("yy"), None => pick(true, "x", "") })); v13 });
    let mut v19: (P, i32) = (if (match Some(Vec::<P>::new()) { Some(v15) => once(|| true), None => false }) { for v16 in 0..2u8 { let _ = (2u8, E::B(7, true));
if false { break }     let mut v17: bool = false; } let v18: u8 = 0u8; (P { a: D(0), b: 0, c: D(10) }, 5) } else { (P { a: D(4), b: 4, c: D(14) }, 8) });
    (7u8, P { a: D(2), b: 2, c: D(12) })
}
fn f4() -> Option<bool> {
    for v20 in 0..2u8 { let mut v24: Option<Vec<P>> = (match E::B(1, false) { E::A(v21) => None::<Vec<P>>, E::B(v22, v23) if v23 => Some(Vec::<P>::new()), _ => Some(Vec::<P>::new()) });
    let v26 = |v25: u8| { let v27: P = P { a: D(6), b: 6, c: D(16) }; let v28: u8 = 5u8; E::C }; let _ = v26(3u8); let _ = v26(3); }
    Some(true)
}
fn f5(a0: P, a1: Option<D>) -> u8 {
    size(D(6))
}
fn main() {
    show!("f0"); let _ = f0((match E::B(7, true) { E::A(v1) => P { a: D(6), b: 6, c: D(16) }, E::B(v2, v3) if v3 => P { a: D(2), b: 2, c: D(12) }, _ => P { a: D(3), b: 3, c: D(13) } }));
    show!("f0"); let _ = f0(P { c: D(8), b: 8u8, a: D(4) });
    show!("f0"); let _ = f0(pick(true, P { a: D(2), b: 2, c: D(12) }, P { a: D(3), b: 3, c: D(13) }));
    show!("f0"); let _ = f0(P { c: D(2), b: 2u8, a: D(7) });
    show!("f1"); let _ = f1(Vec::<P>::new());
    show!("f1"); let _ = f1(({ let mut v4: Vec<P> = Vec::new(); v4.push(P { a: D(4), b: 4, c: D(14) }); v4 }));
    show!("f1"); let _ = f1(pick(false, Vec::<P>::new(), Vec::<P>::new()));
    show!("f1"); let _ = f1(({ let mut v5: Vec<P> = Vec::new(); v5.push(P { a: D(2), b: 2, c: D(12) }); v5 }));
    show!("f2"); let _ = f2((1 as usize));
    show!("f2"); let _ = f2(("yy").len());
    show!("f2"); let _ = f2(((7u8) as usize));
    show!("f2"); let _ = f2((match E::B(7, true) { E::A(v10) => 3usize, E::B(v11, v12) if v12 => 5usize, _ => 6usize }));
    show!("f3"); let _ = f3(({ let _ = Vec::<P>::new(); 2 }), E::B(7, true));
    show!("f3"); let _ = f3(0, E::B(1u8, false));
    show!("f3"); let _ = f3(((4 + 2) % 60), E::A(D(0)));
    show!("f3"); let _ = f3(once(|| 2), E::A(D(0)));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((if true { let v30 = |v29: u8| { for v31 in 0..4u8 { let mut v32: &'static str = "yy";
if false { break }     let _ = (8, 0); } Vec::<i32>::new() }; let _ = v30(6u8); let _ = v30(5); P { a: D(2), b: 2, c: D(12) } } else { let v33: E = E::B(1, false); P { a: D(3), b: 3, c: D(13) } }), Some(D(3)));
    show!("f5"); let _ = f5((match E::B(7, true) { E::A(v34) => P { a: D(7), b: 7, c: D(17) }, E::B(v35, v36) if v36 => P { a: D(4), b: 4, c: D(14) }, _ => P { a: D(4), b: 4, c: D(14) } }), Some(D(3)));
    show!("f5"); let _ = f5((if true { P { a: D(2), b: 2, c: D(12) } } else { let mut v37: (u8, P) = (6u8, P { a: D(5), b: 5, c: D(15) }); P { a: D(1), b: 1, c: D(11) } }), None::<D>);
    show!("f5"); let _ = f5(pick(false, P { a: D(5), b: 5, c: D(15) }, P { a: D(6), b: 6, c: D(16) }), Some(D(0)));
}

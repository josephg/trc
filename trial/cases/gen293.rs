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
fn f0() -> (D, D) {
    ({ if let Some(v1) = Some(2usize) { if let Some(v2) = Some(true) { let v3: (P, Option<D>) = (P { a: D(6), b: 6, c: D(16) }, Some(D(4)));
    let v5 = |v4: u8| { let mut v6: D = D(7); if true { let v7: usize = v1;
    let v8: bool = v2; } else { for v9 in 0..3u8 { let v11 = |v10: u8| { for v12 in 0..2u8 { if true { let mut v13: i32 = 0;
    let mut v14: E = E::B(1, false); }
    let mut v15: E = E::C; } 0u8 }; let _ = v11(7u8); let _ = v11(8);
if false { break }     let _ = P { a: D(5), b: 5, c: D(15) }; } } 6 }; let _ = v5(3u8); let _ = v5(8); } } (D(1), D(0)) })
}
fn f1() -> (usize, &'static str) {
    if let Some(v20) = pick((match E::C { E::A(v16) => false, E::B(v17, v18) if v18 => true, _ => true }), Some("yy"), (None::<u8>).map(|v19| "x")) { let mut v27: bool = (if ((0u8) < (5 as u8)) { let mut v23: Vec<(bool, usize)> = pick(pick((false && true), (4 < 5), ((1usize) < (0usize))), Vec::<(bool, usize)>::new(), (match once(|| None::<D>) { Some(v21) => ({ if ({ true }) { return once(|| (3usize, "x")); } Vec::<(bool, usize)>::new() }), None => ({ let mut v22: u8 = (pick(true, P { a: D(1), b: 1, c: D(11) }, P { a: D(5), b: 5, c: D(15) })).b; Vec::<(bool, usize)>::new() }) })); let v24: Vec<bool> = Vec::<bool>::new(); true } else { show!(7u8); let v26 = |v25: u8| { show!(v25); "" }; let _ = v26(1u8); let _ = v26(2); false });
    let _ = E::C; }
    (3usize, "")
}
fn f2(a0: (i32, i32)) -> Vec<P> {
    pick(false, Vec::<P>::new(), Vec::<P>::new())
}
fn f3(a0: usize, a1: Vec<E>) -> D {
    if ({ if let Some(v28) = Some(true) { if pick(v28, false, true) { return D(7u8); }
    let _ = Vec::<u8>::new(); } if let Some(v29) = Some(3usize) { show!(true);
    let _ = D(7); } false }) { let v30: Option<u8> = Some(0u8);
    if true { return D(8); } }
    D(7)
}
fn f4() -> D {
    mk(({ 5u8 }))
}
fn f5(a0: D) -> D {
    let _ = ({ let mut v32: Vec<usize> = Vec::new(); v32.push(3usize); v32 });
    let v34 = |v33: u8| { D(risk(1u8)) }; let _ = v34(5u8); let _ = v34(1);
    let mut v38: &'static str = ({ (match E::A(a0) { E::A(v35) => p(""), E::B(v36, v37) if v37 => once(|| ""), _ => "" }) });
    D(8)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(once(|| (7, 7)));
    show!("f2"); let _ = f2(({ (3, 6) }));
    show!("f2"); let _ = f2((3, 4));
    show!("f2"); let _ = f2((0, 7));
    show!("f3"); let _ = f3(("x").len(), Vec::<E>::new());
    show!("f3"); let _ = f3(1usize, Vec::<E>::new());
    show!("f3"); let _ = f3(once(|| 8usize), ({ let mut v31: Vec<E> = Vec::new(); v31.push(E::C); v31 }));
    show!("f3"); let _ = f3(((6usize) * 5usize % 20), Vec::<E>::new());
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(mk(0u8));
    show!("f5"); let _ = f5((match None::<D> { Some(v39) => D(3), None => D(6) }));
    show!("f5"); let _ = f5(D(8u8));
    show!("f5"); let _ = f5(pick(false, D(2), D(0)));
}

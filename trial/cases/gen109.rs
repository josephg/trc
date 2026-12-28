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
fn f0(a0: D) -> Option<D> {
    if let Some(v5) = (match E::B(7u8, false) { E::A(v1) => Some(a0), E::B(v2, v3) if v3 => Some(D(6)), _ => (if true { None::<D> } else { let mut v4: i32 = (pick(false, Some(4), Some(8)))?; None::<D> }) }) { let mut v18: &'static str = pick((match app(|_| E::B(7, true), 3u8) { E::A(v6) => (false || true), E::B(v7, v8) if v8 => v8, _ => (if false { false } else { let _ = (((3 == 3) || ((5u8) < (6u8))), ((if true { if (((2 + 1) % 60) < 6) { for v9 in 0..3u8 { let mut v10: bool = true;
    let _ = (6u8, 6usize); }
    let v12 = |v11: u8| { let _ = P { a: D(2), b: 2, c: D(12) }; 6usize }; let _ = v12(8u8); let _ = v12(6); } else { for v13 in 0..4u8 { for v14 in 0..4u8 { let _ = None::<usize>;
    let v16 = |v15: u8| { show!(5u8); let _ = D(3); 2usize }; let _ = v16(4u8); let _ = v16(0); }
if true { continue } } } true } else { if false { return Some(D(1)); } let mut v17: usize = 8usize; false }) && true)); false }) }), "x", "x");
    v18 = v18; }
    None::<D>
}
fn f1(a0: bool) -> &'static str {
    let mut v19: (Option<u8>, i32) = pick(a0, (Some(2u8), 7), (None::<u8>, 1));
    ""
}
fn f2(a0: i32, a1: Vec<bool>) -> usize {
    for v20 in 0..4u8 { let _ = ({ let _ = D(7); (P { a: D(2), b: 2, c: D(12) }, D(1)) });
    let v21: Option<P> = Some(P { a: D(0), b: 0, c: D(10) }); }
    6usize
}
fn f3(a0: (i32, D), a1: i32, a2: i32) -> D {
    show!(((app(|_| (if true { show!("yy"); 6 } else { let _ = Vec::<usize>::new(); let mut v24: D = D(8); a2 }), 8u8)) as u8));
    D(1)
}
fn f4(a0: E, a1: (usize, P)) -> bool {
    if ((false || false) || (match None::<bool> { Some(v25) => v25, None => false })) { let v27 = |v26: u8| { let mut v28: Vec<E> = Vec::<E>::new(); P { a: D(7), b: 7, c: D(17) } }; let _ = v27(1u8); let _ = v27(3);
    if true { return true; } }
    false
}
fn f5(a0: i32) -> usize {
    let v33: Option<E> = Some(once(|| E::A(D(6))));
    f2((match E::A(D(3)) { E::A(v34) => 7, E::B(v35, v36) if v36 => 6, _ => 0 }), Vec::<bool>::new())
}
fn main() {
    show!("f0"); let _ = f0(D(1u8));
    show!("f0"); let _ = f0(pick(true, D(0), D(2)));
    show!("f0"); let _ = f0(D(0u8));
    show!("f0"); let _ = f0(D(5u8));
    show!("f1"); let _ = f1(once(|| false));
    show!("f1"); let _ = f1(false);
    show!("f1"); let _ = f1(((7usize) < (8usize)));
    show!("f1"); let _ = f1(((3usize) == (8usize)));
    show!("f2"); let _ = f2(8, app(|_| Vec::<bool>::new(), 7u8));
    show!("f2"); let _ = f2((6 * 5 % 20), ({ let mut v22: Vec<bool> = Vec::new(); v22.push(true); v22 }));
    show!("f2"); let _ = f2((6 * 8 % 20), ({ let mut v23: Vec<bool> = Vec::new(); v23.push(false); v23 }));
    show!("f2"); let _ = f2(((0 + 0) % 60), Vec::<bool>::new());
    show!("f3"); let _ = f3((4, D(2)), 7, 8);
    show!("f3"); let _ = f3((7, D(0)), 0, 6);
    show!("f3"); let _ = f3((2, D(1)), 3, 3);
    show!("f3"); let _ = f3((7, D(5)), 4, 4);
    show!("f4"); let _ = f4((match E::A(D(6)) { E::A(v29) => E::B(7, true), E::B(v30, v31) if v31 => E::A(D(6)), _ => E::B(4, false) }), (5usize, P { a: D(6), b: 6, c: D(16) }));
    show!("f4"); let _ = f4(once(|| E::B(4, false)), (if true { (8usize, P { a: D(7), b: 7, c: D(17) }) } else { let _ = Some(6u8); (8usize, P { a: D(2), b: 2, c: D(12) }) }));
    show!("f4"); let _ = f4((match Some(false) { Some(v32) => E::A(D(0)), None => E::A(D(3)) }), (5usize, P { a: D(0), b: 0, c: D(10) }));
    show!("f4"); let _ = f4(({ show!(8u8); E::C }), (0usize, P { a: D(2), b: 2, c: D(12) }));
    show!("f5"); let _ = f5((if false { if false { let v37: bool = true; } let v38: u8 = 8u8; 0 } else { let _ = P { a: D(0), b: 0, c: D(10) }; 4 }));
    show!("f5"); let _ = f5(once(|| 8));
    show!("f5"); let _ = f5((match Some(3usize) { Some(v39) => 1, None => 4 }));
    show!("f5"); let _ = f5(((0usize) as i32));
}

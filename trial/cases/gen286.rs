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
fn f0(a0: Option<i32>, a1: i32) -> bool {
    (match Some(E::C) { Some(v1) => pick(true, false, true), None => true })
}
fn f1() -> (u8, &'static str) {
    if (true && true) { return ({ (3u8, "yy") }); }
    let _ = once(|| Some(p("x")));
    (if true { show!(7); let v7: u8 = 1u8; (5u8, "") } else { (7u8, "yy") })
}
fn f2(a0: D, a1: usize, a2: D) -> u8 {
    p((3 as u8))
}
fn f3(a0: (&'static str, i32), a1: P) -> &'static str {
    let v10 = |v9: u8| { show!(v9); let v11: u8 = v9; once(|| v11) }; let _ = v10(7u8); let _ = v10(4);
    let mut v12: u8 = a1.b;
    for v13 in 0..3u8 { let v15 = |v14: u8| { let mut v16: i32 = ({ ((2 + 3) % 60) }); (match (Some(2u8)).map(|v17| 2u8) { Some(v18) => (if true { show!(p(v12)); None::<E> } else { Some(E::B(4, false)) }), None => None::<E> }) }; let _ = v15(7u8); let _ = v15(7);
    let _ = Some(!(match E::C { E::A(v19) => false, E::B(v20, v21) if v21 => v21, _ => true })); }
    let v28: Vec<D> = pick(pick(!true, (true || false), (match E::C { E::A(v22) => true, E::B(v23, v24) if v24 => v24, _ => false })), ({ let mut v27: (bool, Vec<D>) = (pick(f0(None::<i32>, 0), ({ true }), (match Some(E::A(D(3))) { Some(v25) => false, None => false })), ({ let mut v26: Vec<D> = Vec::new(); v26.push(mk(v12)); v26 })); v27 = v27; Vec::<D>::new() }), Vec::<D>::new());
    ""
}
fn f4(a0: usize) -> D {
    if let Some(v30) = pick(((6usize) < (6usize)), Some(E::C), Some(E::C)) { let _ = (if f0((match E::C { E::A(v31) => Some(4), E::B(v32, v33) if v33 => Some(3), _ => None::<i32> }), 7) { v30 } else { let mut v34: usize = a0; E::C });
    let _ = Vec::<i32>::new(); }
    D(4)
}
fn f5(a0: Option<u8>, a1: Option<D>, a2: (u8, u8)) -> Option<bool> {
    Some(pick(false, true, true))
}
fn main() {
    show!("f0"); let _ = f0(({ for v2 in 0..4u8 { let _ = D(3);
if true { continue }     let mut v3: bool = true; } Some(1) }), 0);
    show!("f0"); let _ = f0(Some(5), p(5));
    show!("f0"); let _ = f0(Some(8), (8 * 4 % 20));
    show!("f0"); let _ = f0(once(|| None::<i32>), (match E::C { E::A(v4) => 0, E::B(v5, v6) if v6 => 1, _ => 3 }));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(pick(false, D(1), D(5)), 7usize, D(0));
    show!("f2"); let _ = f2(mk(7u8), once(|| 4usize), D(7));
    show!("f2"); let _ = f2((match None::<&'static str> { Some(v8) => D(2), None => D(8) }), 7usize, D(0));
    show!("f2"); let _ = f2(mk(1u8), pick(false, 8usize, 5usize), D(6));
    show!("f3"); let _ = f3(("x", 4), P { a: D(6), b: 6, c: D(16) });
    show!("f3"); let _ = f3(("yy", 1), P { a: D(7), b: 7, c: D(17) });
    show!("f3"); let _ = f3((match Some(E::B(4, false)) { Some(v29) => ("", 4), None => ("", 5) }), P { a: D(0), b: 0, c: D(10) });
    show!("f3"); let _ = f3(("x", 1), P { a: D(0), b: 0, c: D(10) });
    show!("f4"); let _ = f4(((7usize) * 4usize % 20));
    show!("f4"); let _ = f4(((8u8) as usize));
    show!("f4"); let _ = f4(((7usize) * 5usize % 20));
    show!("f4"); let _ = f4(2usize);
    show!("f5"); let _ = f5(({ let v35: usize = 4usize; None::<u8> }), Some(D(4)), (7u8, 3u8));
    show!("f5"); let _ = f5(({ Some(6u8) }), pick(true, Some(D(3)), None::<D>), (0u8, 3u8));
    show!("f5"); let _ = f5(Some(1u8), (match None::<Option<D>> { Some(v36) => Some(D(8)), None => Some(D(7)) }), (6u8, 1u8));
    show!("f5"); let _ = f5(({ let mut v37: Option<(bool, E)> = None::<(bool, E)>; None::<u8> }), None::<D>, (8u8, 8u8));
}

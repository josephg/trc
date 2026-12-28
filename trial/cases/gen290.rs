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
fn f0(a0: i32, a1: (E, i32)) -> bool {
    let _ = mk(((7u8 + (P { a: D(3), b: 3, c: D(13) }).b) % 60));
    ((false || false) || false)
}
fn f1(a0: P) -> u8 {
    for v3 in 0..3u8 { if (match (match Some(6usize) { Some(v4) => Some(Vec::<usize>::new()), None => None::<Vec<usize>> }) { Some(v5) => (false && true), None => (match None::<D> { Some(v6) => true, None => true }) }) { for v7 in 0..3u8 { let mut v15: &'static str = (if (((6u8 + 7u8) % 60) < v3) { let _ = app(|_| ({ let mut v8: Vec<D> = Vec::new(); v8.push(D(6u8)); v8 }), 4u8); p("") } else { let _ = once(|| pick((true || true), (P { a: D(5), b: 5, c: D(15) }).c, mk(8u8))); ({ let mut v13: (D, &'static str) = (match E::B((match Some(true) { Some(v9) => 4u8, None => v7 }), (1 == 1)) { E::A(v10) => (D(5), "x"), E::B(v11, v12) if v12 => (D(1), "yy"), _ => (D(3), "yy") }); if false { let mut v14: P = P { a: D(7), b: 7, c: D(17) };
    show!(false); } else {  } "" }) });
if false { continue }     let v16: D = D(2); }
    let _ = Vec::<u8>::new(); }
if false { break }     let mut v17: u8 = v3; }
    1u8
}
fn f2(a0: i32, a1: Option<u8>) -> bool {
    let mut v22: i32 = (match E::B((match None::<P> { Some(v18) => 6u8, None => 5u8 }), true) { E::A(v19) => a0, E::B(v20, v21) if v21 => a0, _ => 1 });
    true
}
fn f3() -> E {
    let mut v26: Vec<Vec<usize>> = ({ let mut v24: Vec<Vec<usize>> = Vec::new(); v24.push((if true { (match Some(None::<E>) { Some(v25) => Vec::<usize>::new(), None => Vec::<usize>::new() }) } else { Vec::<usize>::new() })); v24 });
    E::A(D(6))
}
fn f4() -> (usize, D) {
    let _ = (Some((Some(D(8))).more())).map(|v27| f2(4, None::<u8>));
    (0usize, D(3))
}
fn f5(a0: (bool, P), a1: u8, a2: E) -> (i32, u8) {
    (if true { (1, 4u8) } else { (3, 0u8) })
}
fn main() {
    show!("f0"); let _ = f0((match None::<u8> { Some(v1) => 6, None => 3 }), (E::B(1, false), 0));
    show!("f0"); let _ = f0(pick(false, 0, 2), (E::A(D(0)), 2));
    show!("f0"); let _ = f0((match Some(D(0)) { Some(v2) => 4, None => 7 }), (E::B(1, false), 7));
    show!("f0"); let _ = f0(8, (E::B(7, true), 5));
    show!("f1"); let _ = f1(pick(true, P { a: D(0), b: 0, c: D(10) }, P { a: D(3), b: 3, c: D(13) }));
    show!("f1"); let _ = f1(app(|_| P { a: D(3), b: 3, c: D(13) }, 3u8));
    show!("f1"); let _ = f1(P { c: D(3), b: 1u8, a: D(8) });
    show!("f1"); let _ = f1(P { c: D(3), b: 8u8, a: D(8) });
    show!("f2"); let _ = f2(8, Some(6u8));
    show!("f2"); let _ = f2(6, None::<u8>);
    show!("f2"); let _ = f2(({ let v23: usize = 4usize; let _ = D(4); 3 }), Some(2u8));
    show!("f2"); let _ = f2(((8u8) as i32), Some(8u8));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((if true { (true, P { a: D(8), b: 8, c: D(18) }) } else { (false, P { a: D(0), b: 0, c: D(10) }) }), 5u8, E::B(7, true));
    show!("f5"); let _ = f5((true, P { a: D(4), b: 4, c: D(14) }), 8u8, E::B(7, true));
    show!("f5"); let _ = f5((true, P { a: D(1), b: 1, c: D(11) }), 4u8, E::B(4, false));
    show!("f5"); let _ = f5(pick(false, (true, P { a: D(2), b: 2, c: D(12) }), (true, P { a: D(1), b: 1, c: D(11) })), 8u8, E::C);
}

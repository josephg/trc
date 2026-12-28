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
fn f0(a0: u8, a1: Option<i32>, a2: i32) -> i32 {
    a2
}
fn f1(a0: usize, a1: P) -> usize {
    for v5 in 0..4u8 { let _ = ({ let mut v6: E = E::B(6u8, ((4usize) < a0)); P { c: mk(v5), b: v5, a: mk(v5) } });
    let mut v7: D = D(8); }
    6usize
}
fn f2() -> u8 {
    if (match None::<i32> { Some(v11) => false, None => false }) { return (P { a: D(1), b: 1, c: D(11) }).b; }
    show!(once(|| p(7usize)));
    (match Some((7, 1u8)) { Some(v12) => 4u8, None => 5u8 })
}
fn f3(a0: u8) -> bool {
    ({ (false || true) })
}
fn f4() -> Vec<usize> {
    let v22: ((usize, usize), D) = app(|_| pick(app(|_| true, 8u8), ((7usize, 3usize), D(5)), ((7usize, 5usize), D(0))), 2u8);
    let mut v23: u8 = app(|_| pick(f3(5u8), ((7u8 + 3u8) % 60), f2()), 5u8);
    Vec::<usize>::new()
}
fn f5(a0: D) -> i32 {
    let v25 = |v24: u8| { for v26 in 0..4u8 { let _ = P { c: once(|| (match Some("yy") { Some(v27) => D(8), None => D(2) })), b: v24, a: (if ((6usize) == (4usize)) { let _ = D((once(|| P { a: D(5), b: 5, c: D(15) })).b); mk(v26) } else { let _ = D(0); let v28: (Vec<u8>, (D, i32)) = (Vec::<u8>::new(), (D(2), 5)); D(5) }) };
    let _ = Some(D(7)); } false }; let _ = v25(8u8); let _ = v25(1);
    3
}
fn main() {
    show!("f0"); let _ = f0((match None::<(usize, P)> { Some(v1) => 4u8, None => 0u8 }), Some(8), 7);
    show!("f0"); let _ = f0(((4u8 + 2u8) % 60), Some(3), 2);
    show!("f0"); let _ = f0(((1u8 + 3u8) % 60), Some(1), 1);
    show!("f0"); let _ = f0((match E::C { E::A(v2) => 1u8, E::B(v3, v4) if v4 => 2u8, _ => 4u8 }), Some(8), 8);
    show!("f1"); let _ = f1(once(|| 0usize), P { c: D(0), b: 0u8, a: D(4) });
    show!("f1"); let _ = f1(((1usize + 0usize) % 60), P { a: D(5), b: 5, c: D(15) });
    show!("f1"); let _ = f1(5usize, pick(false, P { a: D(0), b: 0, c: D(10) }, P { a: D(0), b: 0, c: D(10) }));
    show!("f1"); let _ = f1(("x").len(), (match E::B(1, false) { E::A(v8) => P { a: D(4), b: 4, c: D(14) }, E::B(v9, v10) if v10 => P { a: D(3), b: 3, c: D(13) }, _ => P { a: D(3), b: 3, c: D(13) } }));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((6 as u8));
    show!("f3"); let _ = f3(({ let mut v13: u8 = 0u8; let mut v14: u8 = v13; v13 }));
    show!("f3"); let _ = f3(({ for v15 in 0..3u8 { for v16 in 0..4u8 { if false { break }     let mut v17: Option<i32> = Some(6); }
    let v18: Option<usize> = Some(5usize); } show!(false); 7u8 }));
    show!("f3"); let _ = f3((match E::C { E::A(v19) => 7u8, E::B(v20, v21) if v21 => 3u8, _ => 2u8 }));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((if true { let v29: bool = true; D(7) } else { let _ = D(4); show!(0usize); D(5) }));
    show!("f5"); let _ = f5((P { a: D(0), b: 0, c: D(10) }).a);
    show!("f5"); let _ = f5(app(|_| D(4), 5u8));
    show!("f5"); let _ = f5(D(3u8));
}

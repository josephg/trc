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
fn f0(a0: E) -> E {
    a0
}
fn f1() -> (usize, usize) {
    (if ((6usize) < (5usize)) { if let Some(v4) = None::<E> { let v5: (Vec<&'static str>, bool) = (Vec::<&'static str>::new(), true);
    show!(4usize); } if let Some(v6) = Some(Some(E::C)) { if true { return (3usize, 4usize); }
    let _ = D(0); } (0usize, 0usize) } else { let v7: Option<E> = Some(E::C); (8usize, 1usize) })
}
fn f2(a0: Option<u8>, a1: D, a2: (i32, P)) -> i32 {
    let _ = P { c: a1, b: (if (match E::B(1, false) { E::A(v8) => true, E::B(v9, v10) if v10 => v10, _ => false }) { if let Some(v11) = Some(p("x")) { if ({ false }) { show!(0); }
    let mut v12: ((bool, usize), E) = ((false, 1usize), E::C); } 0u8 } else { let v13: D = D(5); 1u8 }), a: D(8) };
    2
}
fn f3(a0: bool, a1: D) -> Option<u8> {
    ({ show!(6usize); Some(4u8) })
}
fn f4(a0: u8, a1: P) -> E {
    (if true { E::B(7, true) } else { let mut v18: Vec<usize> = Vec::<usize>::new(); let v20 = |v19: u8| { for v21 in 0..2u8 { show!(2);
    for v22 in 0..3u8 { let mut v23: u8 = v19; } } let _ = D(5); 8u8 }; let _ = v20(1u8); let _ = v20(7); E::C })
}
fn f5() -> Vec<&'static str> {
    if ((match E::A(D(6)) { E::A(v25) => 6usize, E::B(v26, v27) if v27 => 5usize, _ => 5usize }) < (8usize)) { let mut v28: Option<i32> = None::<i32>;
    if true { return Vec::<&'static str>::new(); } } else { let _ = E::B(7, true); }
    Vec::<&'static str>::new()
}
fn main() {
    show!("f0"); let _ = f0((match Some(false) { Some(v1) => E::C, None => E::A(D(0)) }));
    show!("f0"); let _ = f0(E::B(4u8, false));
    show!("f0"); let _ = f0((match Some((0u8, P { a: D(7), b: 7, c: D(17) })) { Some(v2) => E::C, None => E::B(4, false) }));
    show!("f0"); let _ = f0(({ let _ = D(2); let mut v3: Option<(D, bool)> = Some((D(7), true)); E::C }));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((None::<u8>).map(|v14| v14), D(3), (1, P { a: D(4), b: 4, c: D(14) }));
    show!("f2"); let _ = f2(pick(false, Some(3u8), Some(5u8)), D(6), (3, P { a: D(4), b: 4, c: D(14) }));
    show!("f2"); let _ = f2(({ Some(6u8) }), D(2), (0, P { a: D(0), b: 0, c: D(10) }));
    show!("f2"); let _ = f2(Some(4u8), (match E::B(1, false) { E::A(v15) => D(7), E::B(v16, v17) if v17 => D(4), _ => D(8) }), (5, P { a: D(8), b: 8, c: D(18) }));
    show!("f3"); let _ = f3((false || false), D(4));
    show!("f3"); let _ = f3((4 == 8), D(2));
    show!("f3"); let _ = f3((true && false), D(0));
    show!("f3"); let _ = f3((false || true), D(1));
    show!("f4"); let _ = f4(((8u8 + 0u8) % 60), P { a: D(3), b: 3, c: D(13) });
    show!("f4"); let _ = f4((P { a: D(5), b: 5, c: D(15) }).b, (match Some(None::<&'static str>) { Some(v24) => P { a: D(2), b: 2, c: D(12) }, None => P { a: D(7), b: 7, c: D(17) } }));
    show!("f4"); let _ = f4((if false { if true { if true { let _ = E::B(7, true);
    show!(6usize); } } 3u8 } else { 8u8 }), P { a: D(4), b: 4, c: D(14) });
    show!("f4"); let _ = f4((None::<D>).more(), pick(true, P { a: D(7), b: 7, c: D(17) }, P { a: D(3), b: 3, c: D(13) }));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

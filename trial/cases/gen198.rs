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
fn f0(a0: usize, a1: P) -> P {
    let _ = (mk(8u8), ({ let v3: Vec<i32> = (match ({ if true { let mut v1: i32 = 7;
    v1 = (v1 + v1) % 50; } else { show!(4u8); } if true { return P { a: D(2), b: 2, c: D(12) }; } None::<P> }) { Some(v2) => Vec::<i32>::new(), None => Vec::<i32>::new() }); 5u8 }));
    a1
}
fn f1(a0: Vec<i32>, a1: Vec<&'static str>) -> P {
    if app(|_| true, 0u8) { return f0(1usize, P { a: D(7), b: 7, c: D(17) }); }
    P { c: once(|| D(6)), b: ((2u8 + 6u8) % 60), a: D(6) }
}
fn f2(a0: Vec<i32>, a1: (usize, D)) -> Vec<P> {
    show!(p(""));
    let mut v9: D = D((P { c: D(4), b: 1u8, a: D(1) }).b);
    Vec::<P>::new()
}
fn f3(a0: Vec<P>, a1: usize) -> D {
    ({ show!(1); D(6) })
}
fn f4(a0: (i32, u8), a1: D) -> u8 {
    if let Some(v23) = ({ if let Some(v21) = None::<i32> { show!(0usize);
    let mut v22: u8 = 2u8; } Some(D(8)) }) { let mut v24: Option<P> = Some(P { a: D(2), b: 2, c: D(12) }); }
    5u8
}
fn f5() -> Option<D> {
    (Some(None::<D>))?
}
fn main() {
    show!("f0"); let _ = f0(("").len(), P { c: D(0), b: 6u8, a: D(8) });
    show!("f0"); let _ = f0(pick(true, 2usize, 1usize), P { a: D(4), b: 4, c: D(14) });
    show!("f0"); let _ = f0(((4usize) * 3usize % 20), P { c: D(1), b: 6u8, a: D(7) });
    show!("f0"); let _ = f0(({ let _ = Some(D(3)); 4usize }), P { a: D(2), b: 2, c: D(12) });
    show!("f1"); let _ = f1((if true { show!(5usize); Vec::<i32>::new() } else { let mut v4: (i32, D) = (2, D(2)); let v5: &'static str = "x"; Vec::<i32>::new() }), Vec::<&'static str>::new());
    show!("f1"); let _ = f1(({ let v6: bool = false; Vec::<i32>::new() }), Vec::<&'static str>::new());
    show!("f1"); let _ = f1(({ let mut v7: Vec<i32> = Vec::new(); v7.push(7); v7 }), (if true { if false { let _ = (E::A(D(3)), 2);
    let _ = P { a: D(7), b: 7, c: D(17) }; } let _ = D(7); Vec::<&'static str>::new() } else { Vec::<&'static str>::new() }));
    show!("f1"); let _ = f1(({ let v8: P = P { a: D(7), b: 7, c: D(17) }; Vec::<i32>::new() }), Vec::<&'static str>::new());
    show!("f2"); let _ = f2(({ let _ = Vec::<E>::new(); let mut v10: usize = 7usize; Vec::<i32>::new() }), (0usize, D(6)));
    show!("f2"); let _ = f2(({ let mut v11: Vec<i32> = Vec::new(); v11.push(4); v11 }), (4usize, D(1)));
    show!("f2"); let _ = f2(Vec::<i32>::new(), ({ (6usize, D(6)) }));
    show!("f2"); let _ = f2((match None::<Vec<&'static str>> { Some(v12) => Vec::<i32>::new(), None => Vec::<i32>::new() }), (2usize, D(7)));
    show!("f3"); let _ = f3(({ let mut v13: Vec<P> = Vec::new(); v13.push(P { a: D(6), b: 6, c: D(16) }); v13 }), (if false { show!(true); 6usize } else { 8usize }));
    show!("f3"); let _ = f3(({ let mut v14: Vec<P> = Vec::new(); v14.push(P { a: D(2), b: 2, c: D(12) }); v14 }), (match E::C { E::A(v15) => 6usize, E::B(v16, v17) if v17 => 5usize, _ => 4usize }));
    show!("f3"); let _ = f3(({ let _ = Some(3usize); for v18 in 0..2u8 { let _ = Vec::<D>::new();
    let mut v19: usize = 6usize; } Vec::<P>::new() }), 0usize);
    show!("f3"); let _ = f3((match Some((5u8, 6u8)) { Some(v20) => Vec::<P>::new(), None => Vec::<P>::new() }), 5usize);
    show!("f4"); let _ = f4((7, 0u8), (if false { let v25: Option<&'static str> = Some(""); D(1) } else { let mut v26: Vec<usize> = Vec::<usize>::new(); let _ = P { a: D(6), b: 6, c: D(16) }; D(8) }));
    show!("f4"); let _ = f4(app(|_| (8, 4u8), 0u8), D(7u8));
    show!("f4"); let _ = f4(pick(true, (3, 6u8), (0, 5u8)), D(6));
    show!("f4"); let _ = f4((7, 2u8), ({ show!(1usize); show!(false); D(0) }));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

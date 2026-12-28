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
fn f0() -> E {
    (match None::<u8> { Some(v1) => E::B(4, false), None => E::B(4, false) })
}
fn f1() -> Option<usize> {
    let v5: P = (if ((("yy").len()) < ((8usize) * 3usize % 20)) { let _ = (if (match (if true { Some(Some(0u8)) } else { Some(None::<u8>) }) { Some(v2) => false, None => false }) { Vec::<u8>::new() } else { Vec::<u8>::new() }); let v3: (usize, E) = (6usize, E::B(1, false)); P { a: D(0), b: 0, c: D(10) } } else { let mut v4: u8 = 3u8; P { a: D(5), b: 5, c: D(15) } });
    None::<usize>
}
fn f2(a0: Option<P>, a1: u8) -> E {
    (match Some(Vec::<i32>::new()) { Some(v6) => E::B(4, false), None => E::A(D(6)) })
}
fn f3(a0: P) -> i32 {
    let mut v17: &'static str = ({ if (((8u8 + 6u8) % 60) < ((D(8)).get())) { let v12 = |v11: u8| { let v13: D = (app(|_| P { a: D(6), b: 6, c: D(16) }, 2u8)).a; let v14: u8 = v11; false }; let _ = v12(7u8); let _ = v12(2); } else { if let Some(v15) = None::<bool> { if false { return 1; }
    let mut v16: u8 = 0u8; } } "x" });
    7
}
fn f4(a0: usize, a1: Vec<u8>, a2: bool) -> P {
    let v18: u8 = (Some(({ D(5) }))).more();
    P { a: D(1), b: 1, c: D(11) }
}
fn f5(a0: Vec<i32>, a1: u8, a2: bool) -> usize {
    show!(({ a2 }));
    let v25 = |v24: u8| { (match None::<&'static str> { Some(v26) => (E::A(D(6)), 3u8), None => (E::B(7, true), 3u8) }) }; let _ = v25(5u8); let _ = v25(5);
    if (match E::C { E::A(v27) => a2, E::B(v28, v29) if v29 => a2, _ => false }) { return 7usize; }
    4usize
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
    show!("f2"); let _ = f2((if true { let v7: u8 = 0u8; let v8: Option<usize> = Some(6usize); Some(P { a: D(4), b: 4, c: D(14) }) } else { Some(P { a: D(3), b: 3, c: D(13) }) }), 1u8);
    show!("f2"); let _ = f2(Some(P { a: D(5), b: 5, c: D(15) }), ((0u8 + 5u8) % 60));
    show!("f2"); let _ = f2(Some(P { a: D(1), b: 1, c: D(11) }), (match None::<D> { Some(v9) => 6u8, None => 0u8 }));
    show!("f2"); let _ = f2((match Some(Vec::<u8>::new()) { Some(v10) => None::<P>, None => Some(P { a: D(6), b: 6, c: D(16) }) }), 0u8);
    show!("f3"); let _ = f3(P { c: D(4), b: 5u8, a: D(0) });
    show!("f3"); let _ = f3(P { c: D(1), b: 7u8, a: D(6) });
    show!("f3"); let _ = f3(P { a: D(1), b: 1, c: D(11) });
    show!("f3"); let _ = f3(P { c: D(6), b: 2u8, a: D(4) });
    show!("f4"); let _ = f4(((8usize + 5usize) % 60), Vec::<u8>::new(), true);
    show!("f4"); let _ = f4(("x").len(), ({ let mut v19: Vec<u8> = Vec::new(); v19.push(6u8); v19 }), false);
    show!("f4"); let _ = f4(1usize, (match Some((8u8, E::C)) { Some(v20) => Vec::<u8>::new(), None => Vec::<u8>::new() }), true);
    show!("f4"); let _ = f4((match E::C { E::A(v21) => 1usize, E::B(v22, v23) if v23 => 0usize, _ => 2usize }), Vec::<u8>::new(), false);
    show!("f5"); let _ = f5(({ let mut v30: Vec<i32> = Vec::new(); v30.push(8); v30 }), app(|_| 4u8, 0u8), true);
    show!("f5"); let _ = f5(({ let mut v31: Vec<i32> = Vec::new(); v31.push(7); v31 }), (match E::B(7, true) { E::A(v32) => 6u8, E::B(v33, v34) if v34 => 8u8, _ => 0u8 }), true);
    show!("f5"); let _ = f5(({ let mut v35: Vec<i32> = Vec::new(); v35.push(7); v35 }), ((2u8 + 7u8) % 60), true);
    show!("f5"); let _ = f5(({ let mut v36: Vec<i32> = Vec::new(); v36.push(0); v36 }), risk(4u8), false);
}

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
fn f0(a0: D, a1: i32) -> P {
    if let Some(v2) = (pick(true, None::<u8>, Some(4u8))).map(|v1| v1) { let v3: P = P { a: D(7), b: 7, c: D(17) };
    let v5 = |v4: u8| { let mut v6: i32 = 3; let _ = Vec::<&'static str>::new(); (8u8, 7) }; let _ = v5(1u8); let _ = v5(3); }
    P { a: D(6), b: 6, c: D(16) }
}
fn f1(a0: Vec<i32>) -> Option<u8> {
    (app(|_| None::<u8>, 3u8)).map(|v10| 6u8)
}
fn f2(a0: u8) -> u8 {
    let v14: E = E::B(((a0 * 8u8 % 20) * 2u8 % 20), ((app(|_| 1u8, 3u8)) < (once(|| 1u8))));
    2u8
}
fn f3(a0: i32, a1: E, a2: Vec<&'static str>) -> i32 {
    show!(p(""));
    let _ = mk((match (match E::B(1, false) { E::A(v15) => Some(4u8), E::B(v16, v17) if v17 => Some(5u8), _ => None::<u8> }) { Some(v18) => once(|| v18), None => (P { a: D(7), b: 7, c: D(17) }).b }));
    a0
}
fn f4(a0: D, a1: bool, a2: D) -> Option<u8> {
    (Some(8u8)).map(|v19| 8u8)
}
fn f5(a0: (D, D), a1: Vec<D>, a2: Vec<u8>) -> (i32, D) {
    (match None::<&'static str> { Some(v21) => (8, D(0)), None => (4, D(0)) })
}
fn main() {
    show!("f0"); let _ = f0(once(|| D(3)), pick(false, 8, 7));
    show!("f0"); let _ = f0((match E::A(D(3)) { E::A(v7) => D(3), E::B(v8, v9) if v9 => D(4), _ => D(0) }), 0);
    show!("f0"); let _ = f0((P { a: D(7), b: 7, c: D(17) }).c, ({ 5 }));
    show!("f0"); let _ = f0((P { a: D(4), b: 4, c: D(14) }).c, ((2 + 6) % 60));
    show!("f1"); let _ = f1(({ let mut v11: Vec<i32> = Vec::new(); v11.push(4); v11 }));
    show!("f1"); let _ = f1((if true { let _ = (P { a: D(6), b: 6, c: D(16) }, P { a: D(8), b: 8, c: D(18) }); let mut v12: Vec<P> = Vec::<P>::new(); Vec::<i32>::new() } else { let mut v13: usize = 4usize; Vec::<i32>::new() }));
    show!("f1"); let _ = f1((if true { Vec::<i32>::new() } else { Vec::<i32>::new() }));
    show!("f1"); let _ = f1(once(|| Vec::<i32>::new()));
    show!("f2"); let _ = f2(1u8);
    show!("f2"); let _ = f2(({ show!(4); 5u8 }));
    show!("f2"); let _ = f2(p(5u8));
    show!("f2"); let _ = f2(pick(false, 1u8, 4u8));
    show!("f3"); let _ = f3(((8 + 6) % 60), E::C, Vec::<&'static str>::new());
    show!("f3"); let _ = f3(3, E::B(4u8, true), Vec::<&'static str>::new());
    show!("f3"); let _ = f3(once(|| 2), pick(false, E::C, E::A(D(0))), Vec::<&'static str>::new());
    show!("f3"); let _ = f3(pick(false, 2, 6), E::A(D(0)), Vec::<&'static str>::new());
    show!("f4"); let _ = f4(D(7), (false && true), D(7));
    show!("f4"); let _ = f4(D(2u8), (if true { true } else { false }), D(1));
    show!("f4"); let _ = f4(mk(1u8), ((4u8) < (4u8)), D(8));
    show!("f4"); let _ = f4((if false { let mut v20: Vec<(u8, bool)> = Vec::<(u8, bool)>::new(); D(2) } else { D(1) }), true, D(3));
    show!("f5"); let _ = f5((if true { (D(3), D(6)) } else { let _ = (D(8), 0u8); (D(2), D(3)) }), Vec::<D>::new(), Vec::<u8>::new());
    show!("f5"); let _ = f5((D(3), D(2)), Vec::<D>::new(), Vec::<u8>::new());
    show!("f5"); let _ = f5((D(2), D(1)), Vec::<D>::new(), Vec::<u8>::new());
    show!("f5"); let _ = f5((D(6), D(6)), Vec::<D>::new(), Vec::<u8>::new());
}

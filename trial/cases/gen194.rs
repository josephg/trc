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
fn f0(a0: bool, a1: D, a2: D) -> Vec<D> {
    let mut v6: &'static str = (match E::A(pick(false, D(3), D(8))) { E::A(v1) => pick(a0, p(""), ({ "x" })), E::B(v2, v3) if v3 => pick(v3, p("yy"), p("yy")), _ => (match ({ let v4: D = a1; Some(Some(2u8)) }) { Some(v5) => "yy", None => "" }) });
    Vec::<D>::new()
}
fn f1(a0: u8) -> usize {
    let _ = D(a0);
    let v10: bool = !(a0 < (once(|| 6u8)));
    3usize
}
fn f2(a0: usize, a1: E) -> P {
    P { c: D(8u8), b: 0u8, a: D(5) }
}
fn f3(a0: Option<P>) -> D {
    let _ = P { c: pick(((4u8) < (3u8)), mk(5u8), (if false { let _ = Some(2); D(1) } else { let mut v23: Option<&'static str> = ({ let _ = Vec::<i32>::new(); None::<&'static str> }); D(3) })), b: 3u8, a: D(8) };
    D(1)
}
fn f4(a0: bool, a1: D) -> bool {
    if a0 { return (true || a0); }
    let _ = ({ let mut v24: Vec<u8> = Vec::new(); v24.push(pick(a0, (if a0 { show!(true); 3u8 } else { let mut v25: usize = 2usize; 2u8 }), 3u8)); v24 });
    a0
}
fn f5(a0: Option<usize>, a1: D) -> P {
    app(|_| P { a: D(5), b: 5, c: D(15) }, 2u8)
}
fn main() {
    show!("f0"); let _ = f0((3 < 1), D(2), D(8));
    show!("f0"); let _ = f0((6 < 6), D(7), D(1));
    show!("f0"); let _ = f0((match E::C { E::A(v7) => true, E::B(v8, v9) if v9 => true, _ => false }), D(5), D(0));
    show!("f0"); let _ = f0(!false, ({ D(0) }), D(5));
    show!("f1"); let _ = f1((P { a: D(0), b: 0, c: D(10) }).b);
    show!("f1"); let _ = f1(pick(true, 6u8, 7u8));
    show!("f1"); let _ = f1(pick(true, 1u8, 0u8));
    show!("f1"); let _ = f1(2u8);
    show!("f2"); let _ = f2(((8usize) * 4usize % 20), (if false { for v11 in 0..4u8 { let mut v12: E = E::C;
    if true { let mut v13: D = D(6);
    let mut v14: u8 = 2u8; } } E::A(D(6)) } else { if false { let mut v15: bool = true;
    let v16: D = D(6); } else {  } E::B(7, true) }));
    show!("f2"); let _ = f2(f1(2u8), (match E::B(4, false) { E::A(v17) => E::A(D(6)), E::B(v18, v19) if v19 => E::B(1, false), _ => E::C }));
    show!("f2"); let _ = f2((match E::B(7, true) { E::A(v20) => 8usize, E::B(v21, v22) if v22 => 1usize, _ => 7usize }), E::C);
    show!("f2"); let _ = f2(pick(true, 8usize, 7usize), E::A(D(0)));
    show!("f3"); let _ = f3(Some(P { a: D(5), b: 5, c: D(15) }));
    show!("f3"); let _ = f3(Some(P { a: D(4), b: 4, c: D(14) }));
    show!("f3"); let _ = f3(Some(P { a: D(5), b: 5, c: D(15) }));
    show!("f3"); let _ = f3(Some(P { a: D(4), b: 4, c: D(14) }));
    show!("f4"); let _ = f4(true, D(5u8));
    show!("f4"); let _ = f4((true && true), D(5));
    show!("f4"); let _ = f4(once(|| false), (match Some(Vec::<usize>::new()) { Some(v26) => D(1), None => D(7) }));
    show!("f4"); let _ = f4((match E::B(4, false) { E::A(v27) => true, E::B(v28, v29) if v29 => v29, _ => true }), D(0));
    show!("f5"); let _ = f5(Some(0usize), (match Some(4u8) { Some(v30) => D(5), None => D(7) }));
    show!("f5"); let _ = f5((Some(4u8)).map(|v31| 1usize), D(8));
    show!("f5"); let _ = f5((match E::A(D(3)) { E::A(v32) => Some(3usize), E::B(v33, v34) if v34 => Some(5usize), _ => Some(3usize) }), D(5));
    show!("f5"); let _ = f5((match Some((D(6), true)) { Some(v35) => Some(2usize), None => Some(8usize) }), D(3));
}

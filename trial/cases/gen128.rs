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
fn f0() -> (i32, D) {
    (4, D(7))
}
fn f1(a0: E, a1: usize) -> Option<u8> {
    let v4: (i32, usize) = ((match E::C { E::A(v1) => pick(false, 7, 1), E::B(v2, v3) if v3 => ((7 + 6) % 60), _ => 0 }), a1);
    Some(8u8)
}
fn f2(a0: Vec<i32>, a1: &'static str) -> usize {
    let mut v9: Option<i32> = ({ let v8 = |v7: u8| { show!(a1); Some(3usize) }; let _ = v8(1u8); let _ = v8(2); Some(3) });
    1usize
}
fn f3(a0: bool, a1: D) -> P {
    let mut v18: Option<usize> = Some(({ (match E::B(7, true) { E::A(v15) => 4usize, E::B(v16, v17) if v17 => 0usize, _ => 5usize }) }));
    if a0 { let v19: bool = !a0;
    let _ = a1; }
    let mut v20: &'static str = p("yy");
    v18 = v18;
    let v22 = |v21: u8| { a0 }; let _ = v22(7u8); let _ = v22(7);
    let _ = E::B((pick(true, P { a: D(7), b: 7, c: D(17) }, P { a: D(1), b: 1, c: D(11) })).b, a0);
    let mut v26: D = (match ({ if (4 < 8) { return P { a: D(2), b: 2, c: D(12) }; } E::B(1, false) }) { E::A(v23) => D(5), E::B(v24, v25) if v25 => D(5), _ => D(8) });
    P { a: D(8), b: 8, c: D(18) }
}
fn f4(a0: u8, a1: i32, a2: E) -> Vec<D> {
    ({ let mut v30: Vec<D> = Vec::new(); v30.push(pick(true, D(7), D(5))); v30 })
}
fn f5(a0: &'static str) -> D {
    if let Some(v34) = Some(false) { let _ = Vec::<E>::new();
    let v36 = |v35: u8| { let mut v37: D = D(2); None::<D> }; let _ = v36(1u8); let _ = v36(7); }
    D(0)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(app(|_| E::A(D(0)), 6u8), 6usize);
    show!("f1"); let _ = f1(({ let v5: P = P { a: D(1), b: 1, c: D(11) }; E::B(1, false) }), 5usize);
    show!("f1"); let _ = f1((match None::<E> { Some(v6) => E::A(D(6)), None => E::A(D(3)) }), 4usize);
    show!("f1"); let _ = f1(E::A(D(0)), app(|_| 2usize, 6u8));
    show!("f2"); let _ = f2(({ let mut v10: Vec<i32> = Vec::new(); v10.push(8); v10 }), p(""));
    show!("f2"); let _ = f2(pick(false, Vec::<i32>::new(), Vec::<i32>::new()), "");
    show!("f2"); let _ = f2(({ let mut v11: Vec<i32> = Vec::new(); v11.push(3); v11 }), p("yy"));
    show!("f2"); let _ = f2((match E::C { E::A(v12) => Vec::<i32>::new(), E::B(v13, v14) if v14 => Vec::<i32>::new(), _ => Vec::<i32>::new() }), "x");
    show!("f3"); let _ = f3((true && true), D(3));
    show!("f3"); let _ = f3((match Some(Vec::<i32>::new()) { Some(v27) => false, None => true }), D(8));
    show!("f3"); let _ = f3(((6u8) < (6u8)), D(5));
    show!("f3"); let _ = f3(!true, ({ for v28 in 0..2u8 { if true { let _ = ("yy", "yy");
    let _ = (false, true); }
    let mut v29: &'static str = "yy"; } D(3) }));
    show!("f4"); let _ = f4(risk(5u8), (match E::C { E::A(v31) => 4, E::B(v32, v33) if v33 => 3, _ => 0 }), E::B(4, false));
    show!("f4"); let _ = f4((P { a: D(5), b: 5, c: D(15) }).b, once(|| 4), E::C);
    show!("f4"); let _ = f4(((0u8 + 8u8) % 60), 7, E::C);
    show!("f4"); let _ = f4(((5u8 + 3u8) % 60), 1, E::C);
    show!("f5"); let _ = f5(pick(true, "", ""));
    show!("f5"); let _ = f5((match Some(0) { Some(v38) => "yy", None => "x" }));
    show!("f5"); let _ = f5(({ "" }));
    show!("f5"); let _ = f5("x");
}

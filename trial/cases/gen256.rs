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
fn f0(a0: P, a1: &'static str, a2: D) -> P {
    let mut v1: P = a0;
    if ((3usize) == (5usize)) { return P { c: a2, b: 7u8, a: D(4) }; }
    let _ = v1;
    ({ if (5 < 7) { let mut v2: E = E::C;
    show!(0); } else { let v3: u8 = 3u8; } let _ = Vec::<E>::new(); P { a: D(4), b: 4, c: D(14) } })
}
fn f1(a0: i32, a1: P, a2: u8) -> E {
    E::A((match Some(D(3)) { Some(v4) => v4, None => D(8) }))
}
fn f2() -> &'static str {
    if (match None::<Option<D>> { Some(v9) => false, None => false }) { return (match E::A(D(6)) { E::A(v10) => "x", E::B(v11, v12) if v12 => "", _ => "x" }); }
    let _ = ({ let mut v13: Vec<E> = Vec::new(); v13.push(app(|_| E::A(D(6)), 1u8)); v13 });
    (match E::B(3u8, true) { E::A(v14) => "x", E::B(v15, v16) if v16 => "x", _ => "yy" })
}
fn f3(a0: &'static str, a1: D, a2: (D, u8)) -> i32 {
    let mut v18: usize = ((match Some(E::C) { Some(v17) => a1.eat(), None => ((4u8 + 5u8) % 60) }) as usize);
    v18 = v18;
    5
}
fn f4() -> D {
    D(once(|| 7u8))
}
fn f5(a0: D) -> E {
    let mut v20: i32 = ((1 as usize) as i32);
    let mut v27: P = (match (match pick(true, E::A(D(3)), E::A(D(3))) { E::A(v21) => E::B(1u8, false), E::B(v22, v23) if v23 => E::A(D(6)), _ => E::C }) { E::A(v24) => P { a: D(7), b: 7, c: D(17) }, E::B(v25, v26) if v26 => P { a: D(6), b: 6, c: D(16) }, _ => P { a: D(0), b: 0, c: D(10) } });
    E::B(4, false)
}
fn main() {
    show!("f0"); let _ = f0(P { c: D(3), b: 1u8, a: D(0) }, "yy", D(1));
    show!("f0"); let _ = f0(P { c: D(0), b: 7u8, a: D(0) }, "", D(7));
    show!("f0"); let _ = f0(({ P { a: D(4), b: 4, c: D(14) } }), p(""), D(8));
    show!("f0"); let _ = f0(P { c: D(2), b: 1u8, a: D(7) }, "", D(7));
    show!("f1"); let _ = f1(once(|| 6), ({ for v5 in 0..3u8 { show!(0);
if false { break }     let v6: u8 = v5; } let mut v7: Option<Vec<usize>> = None::<Vec<usize>>; P { a: D(8), b: 8, c: D(18) } }), 3u8);
    show!("f1"); let _ = f1(((0usize) as i32), P { c: D(4), b: 7u8, a: D(4) }, 5u8);
    show!("f1"); let _ = f1((match None::<usize> { Some(v8) => 7, None => 4 }), P { a: D(1), b: 1, c: D(11) }, 2u8);
    show!("f1"); let _ = f1(3, P { c: D(7), b: 3u8, a: D(2) }, 3u8);
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(p(""), D(6u8), (D(2), 3u8));
    show!("f3"); let _ = f3(p(""), mk(1u8), (D(5), 8u8));
    show!("f3"); let _ = f3(({ let _ = Vec::<D>::new(); "yy" }), D(4), (D(1), 5u8));
    show!("f3"); let _ = f3(p("x"), (match Some(true) { Some(v19) => D(3), None => D(4) }), (D(7), 1u8));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((P { a: D(5), b: 5, c: D(15) }).c);
    show!("f5"); let _ = f5(app(|_| D(7), 8u8));
    show!("f5"); let _ = f5((if false { D(7) } else { show!(2u8); D(6) }));
    show!("f5"); let _ = f5(mk(4u8));
}

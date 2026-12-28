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
fn f0() -> usize {
    (((match E::A(D(0)) { E::A(v1) => 2usize, E::B(v2, v3) if v3 => 0usize, _ => 0usize }) + 1usize) % 60)
}
fn f1() -> D {
    let mut v6: Vec<Option<u8>> = ({ let mut v4: Vec<Option<u8>> = Vec::new(); v4.push((Some(4u8)).map(|v5| 8u8)); v4 });
    v6 = v6;
    let v9: bool = (match Some(mk(0u8)) { Some(v7) => (if true { true } else { let v8: (Vec<E>, D) = (Vec::<E>::new(), D(8)); let _ = D(8); true }), None => false });
    D(4)
}
fn f2(a0: P, a1: &'static str) -> E {
    app(|_| E::A(D(6)), 3u8)
}
fn f3(a0: &'static str, a1: &'static str) -> (P, u8) {
    let v15 = |v14: u8| { ({ let mut v16: Vec<P> = Vec::new(); v16.push(P { c: D(7), b: v14, a: D(3) }); v16 }) }; let _ = v15(8u8); let _ = v15(4);
    let mut v20: u8 = ((match E::B(7, true) { E::A(v17) => 8, E::B(v18, v19) if v19 => 2, _ => 5 }) as u8);
    once(|| (P { a: D(1), b: 1, c: D(11) }, v20))
}
fn f4(a0: u8) -> D {
    for v21 in 0..2u8 { let _ = (once(|| once(|| 0)), P { c: mk(8u8), b: a0, a: D(8) });
if true { continue }     let mut v22: &'static str = "x"; }
    D(1)
}
fn f5(a0: i32) -> i32 {
    let v24 = |v23: u8| { let v31: i32 = (match (pick(true, Some(4u8), None::<u8>)).map(|v25| (match None::<i32> { Some(v26) => a0, None => 6 })) { Some(v27) => ((match E::C { E::A(v28) => 4, E::B(v29, v30) if v30 => 4, _ => a0 }) * 1 % 20), None => app(|_| a0, 6u8) }); D(v23) }; let _ = v24(1u8); let _ = v24(1);
    show!(pick((match once(|| Some((D(4), 6))) { Some(v32) => (false && false), None => pick(false, true, false) }), pick((match Some(D(1)) { Some(v33) => true, None => true }), ({ 8usize }), app(|_| 0usize, 2u8)), (((4usize + 3usize) % 60) * 3usize % 20)));
    let _ = (match Some(((3u8 + 3u8) % 60)) { Some(v34) => Vec::<E>::new(), None => Vec::<E>::new() });
    6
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
    show!("f2"); let _ = f2((match E::A(D(3)) { E::A(v10) => P { a: D(5), b: 5, c: D(15) }, E::B(v11, v12) if v12 => P { a: D(7), b: 7, c: D(17) }, _ => P { a: D(1), b: 1, c: D(11) } }), "yy");
    show!("f2"); let _ = f2((match Some(false) { Some(v13) => P { a: D(8), b: 8, c: D(18) }, None => P { a: D(7), b: 7, c: D(17) } }), "x");
    show!("f2"); let _ = f2(pick(true, P { a: D(5), b: 5, c: D(15) }, P { a: D(4), b: 4, c: D(14) }), "x");
    show!("f2"); let _ = f2(P { c: D(4), b: 3u8, a: D(0) }, "yy");
    show!("f3"); let _ = f3(p(""), once(|| "x"));
    show!("f3"); let _ = f3("x", p("x"));
    show!("f3"); let _ = f3(p(""), "x");
    show!("f3"); let _ = f3(p("yy"), p("x"));
    show!("f4"); let _ = f4(app(|_| 1u8, 6u8));
    show!("f4"); let _ = f4(((6u8 + 0u8) % 60));
    show!("f4"); let _ = f4(risk(3u8));
    show!("f4"); let _ = f4(((8u8 + 3u8) % 60));
    show!("f5"); let _ = f5(0);
    show!("f5"); let _ = f5(1);
    show!("f5"); let _ = f5(2);
    show!("f5"); let _ = f5((5 * 3 % 20));
}

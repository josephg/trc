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
fn f0() -> (D, bool) {
    ((match E::C { E::A(v1) => D(6), E::B(v2, v3) if v3 => D(7), _ => D(4) }), true)
}
fn f1(a0: D, a1: i32) -> D {
    let v4: D = D(((2u8 + 0u8) % 60));
    D(3)
}
fn f2(a0: D, a1: Option<E>, a2: bool) -> (P, D) {
    let _ = mk(2u8);
    let mut v14: P = P { c: mk(p(6u8)), b: ((risk(6u8)) * 8u8 % 20), a: a0 };
    let _ = (if !a2 { let v15: E = E::A(D(p(2u8))); Some(once(|| P { a: D(5), b: 5, c: D(15) })) } else { (if a2 { v14 = v14; Some(P { a: D(6), b: 6, c: D(16) }) } else { Some(P { a: D(6), b: 6, c: D(16) }) }) });
    let v17 = |v16: u8| { (match app(|_| E::A(D(3)), 0u8) { E::A(v18) => ({ for v21 in 0..3u8 { let v22: (Option<usize>, (&'static str, D)) = pick(a2, (None::<usize>, ("yy", D(0))), (Some(2usize), app(|_| ("", D(6)), 6u8)));
if a2 { break }     let v23: (&'static str, u8) = (p(""), v16); } let _ = E::A(D((P { a: D(8), b: 8, c: D(18) }).b)); Vec::<D>::new() }), E::B(v19, v20) if v20 => pick(a2, Vec::<D>::new(), Vec::<D>::new()), _ => Vec::<D>::new() }) }; let _ = v17(0u8); let _ = v17(1);
    (P { a: D(4), b: 4, c: D(14) }, D(4))
}
fn f3(a0: i32, a1: u8) -> E {
    E::B(a1, true)
}
fn f4(a0: P, a1: P, a2: u8) -> D {
    mk(p(8u8))
}
fn f5(a0: &'static str, a1: i32) -> bool {
    let mut v33: Vec<bool> = ({ let mut v30: Vec<bool> = Vec::new(); v30.push(({ let mut v31: (bool, Option<bool>) = (false, None::<bool>); let mut v32: i32 = 5; true })); v30 });
    false
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(D(2u8), ({ for v5 in 0..4u8 { let v6: u8 = 4u8;
if true { break }     let v8 = |v7: u8| { (0u8, P { a: D(5), b: 5, c: D(15) }) }; let _ = v8(0u8); let _ = v8(4); } let v9: D = D(8); 2 }));
    show!("f1"); let _ = f1(D(0u8), ((2usize) as i32));
    show!("f1"); let _ = f1((match None::<P> { Some(v10) => D(8), None => D(8) }), 2);
    show!("f1"); let _ = f1(D(6u8), (match E::B(4, false) { E::A(v11) => 3, E::B(v12, v13) if v13 => 6, _ => 7 }));
    show!("f2"); let _ = f2((match E::B(1, false) { E::A(v24) => D(8), E::B(v25, v26) if v26 => D(4), _ => D(7) }), None::<E>, true);
    show!("f2"); let _ = f2(pick(true, D(4), D(6)), Some(E::A(D(6))), false);
    show!("f2"); let _ = f2(D(2u8), Some(E::B(1, false)), false);
    show!("f2"); let _ = f2((match E::C { E::A(v27) => D(1), E::B(v28, v29) if v29 => D(5), _ => D(7) }), Some(E::A(D(3))), false);
    show!("f3"); let _ = f3(7, ((3u8 + 7u8) % 60));
    show!("f3"); let _ = f3(pick(true, 6, 2), 5u8);
    show!("f3"); let _ = f3(3, pick(true, 5u8, 6u8));
    show!("f3"); let _ = f3(1, ({ 6u8 }));
    show!("f4"); let _ = f4(P { c: D(6), b: 2u8, a: D(8) }, P { a: D(4), b: 4, c: D(14) }, 8u8);
    show!("f4"); let _ = f4(P { c: D(3), b: 7u8, a: D(5) }, P { a: D(3), b: 3, c: D(13) }, 4u8);
    show!("f4"); let _ = f4(pick(false, P { a: D(5), b: 5, c: D(15) }, P { a: D(1), b: 1, c: D(11) }), P { a: D(2), b: 2, c: D(12) }, 6u8);
    show!("f4"); let _ = f4(({ let _ = (D(5), ""); P { a: D(7), b: 7, c: D(17) } }), P { a: D(5), b: 5, c: D(15) }, 8u8);
    show!("f5"); let _ = f5(p("x"), ((8 + 1) % 60));
    show!("f5"); let _ = f5((match E::B(1, false) { E::A(v34) => "x", E::B(v35, v36) if v36 => "x", _ => "yy" }), 3);
    show!("f5"); let _ = f5((match Some(Some(P { a: D(1), b: 1, c: D(11) })) { Some(v37) => "yy", None => "yy" }), 2);
    show!("f5"); let _ = f5(pick(false, "yy", "x"), 3);
}

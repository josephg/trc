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
fn f0(a0: i32) -> P {
    P { c: pick(false, D(7), D(4)), b: 5u8, a: D(1) }
}
fn f1() -> i32 {
    let v10: i32 = ((if true { let _ = Vec::<bool>::new(); let v5 = |v4: u8| { show!(false); let v6: Option<(P, &'static str)> = Some((P { a: D(3), b: 3, c: D(13) }, "yy")); "x" }; let _ = v5(6u8); let _ = v5(8); 1u8 } else { for v7 in 0..2u8 { let mut v8: E = E::A(D(0));
if true { continue }     for v9 in 0..3u8 { show!(4);
    let _ = Vec::<D>::new(); } } 1u8 }) as i32);
    8
}
fn f2(a0: D) -> E {
    let v12 = |v11: u8| { let _ = once(|| pick(((2usize) < (4usize)), E::A(D(5)), ({ let mut v13: u8 = v11; let mut v15: D = ({ let v14: &'static str = p(""); let _ = Vec::<E>::new(); D(3) }); E::C }))); D(2) }; let _ = v12(4u8); let _ = v12(4);
    E::B(4, false)
}
fn f3(a0: D, a1: Option<D>) -> i32 {
    let _ = a0;
    let v16: D = D(({ ((5u8 + 1u8) % 60) }));
    3
}
fn f4(a0: u8, a1: (E, &'static str), a2: usize) -> Vec<E> {
    ({ ({ let mut v23: Vec<E> = Vec::new(); v23.push(E::C); v23 }) })
}
fn f5(a0: Vec<bool>, a1: P) -> E {
    let mut v27: usize = (match E::C { E::A(v24) => 6usize, E::B(v25, v26) if v26 => 1usize, _ => 6usize });
    ({ if let Some(v28) = None::<u8> { let v29: Option<u8> = Some(3u8);
    let _ = a1; } v27 = v27; E::C })
}
fn main() {
    show!("f0"); let _ = f0((match E::C { E::A(v1) => 0, E::B(v2, v3) if v3 => 0, _ => 4 }));
    show!("f0"); let _ = f0(((7usize) as i32));
    show!("f0"); let _ = f0(((1 + 7) % 60));
    show!("f0"); let _ = f0(((4usize) as i32));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(D(2u8));
    show!("f2"); let _ = f2(mk(1u8));
    show!("f2"); let _ = f2(once(|| D(0)));
    show!("f2"); let _ = f2(pick(false, D(7), D(3)));
    show!("f3"); let _ = f3(D(5), once(|| Some(D(2))));
    show!("f3"); let _ = f3(D(8u8), (match Some(3) { Some(v17) => Some(D(6)), None => None::<D> }));
    show!("f3"); let _ = f3((P { a: D(8), b: 8, c: D(18) }).c, (match E::C { E::A(v18) => Some(D(7)), E::B(v19, v20) if v20 => Some(D(1)), _ => Some(D(2)) }));
    show!("f3"); let _ = f3(({ if false { for v21 in 0..3u8 { if false { continue }     let _ = (E::C, D(5)); }
    let v22: i32 = 0; } D(5) }), Some(D(0)));
    show!("f4"); let _ = f4(pick(true, 5u8, 5u8), (E::A(D(6)), "x"), 6usize);
    show!("f4"); let _ = f4(risk(5u8), (E::B(4, false), "x"), 5usize);
    show!("f4"); let _ = f4((if false { 4u8 } else { 2u8 }), (E::B(4, false), ""), 2usize);
    show!("f4"); let _ = f4(risk(7u8), (E::C, ""), 4usize);
    show!("f5"); let _ = f5(({ let mut v30: Vec<bool> = Vec::new(); v30.push(true); v30 }), ({ P { a: D(7), b: 7, c: D(17) } }));
    show!("f5"); let _ = f5(({ let mut v31: Vec<bool> = Vec::new(); v31.push(true); v31 }), (match E::C { E::A(v32) => P { a: D(6), b: 6, c: D(16) }, E::B(v33, v34) if v34 => P { a: D(0), b: 0, c: D(10) }, _ => P { a: D(1), b: 1, c: D(11) } }));
    show!("f5"); let _ = f5((if true { let v35: bool = false; for v36 in 0..2u8 { let _ = Some("x"); } Vec::<bool>::new() } else { let mut v37: D = D(3); show!(0); Vec::<bool>::new() }), P { a: D(7), b: 7, c: D(17) });
    show!("f5"); let _ = f5(({ let mut v38: Vec<bool> = Vec::new(); v38.push(false); v38 }), P { c: D(2), b: 5u8, a: D(6) });
}

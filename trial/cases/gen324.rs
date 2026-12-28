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
    let v2 = |v1: u8| { ({ let v8: bool = (match Some((7 * 8 % 20)) { Some(v3) => ({ !true }), None => ((if true { let _ = (match (if false { Some(5u8) } else { let mut v5: Option<E> = Some(E::B(1, false)); None::<u8> }).map(|v4| None::<&'static str>) { Some(v6) => Some(4u8), None => Some(8u8) }); for v7 in 0..2u8 { show!(1);
if true { break }     show!(5u8); } true } else { true }) && true) }); 7usize }) }; let _ = v2(3u8); let _ = v2(3);
    E::C
}
fn f1(a0: Option<D>, a1: &'static str, a2: P) -> (E, D) {
    let v9: &'static str = p("x");
    (E::B(0u8, true), D(5))
}
fn f2() -> i32 {
    let v14 = |v13: u8| { let mut v15: D = D(v13); (if false { P { a: D(2), b: 2, c: D(12) } } else { let mut v23: (usize, Option<P>) = (if (match E::C { E::A(v16) => false, E::B(v17, v18) if v18 => v18, _ => false }) { let v20 = |v19: u8| { let mut v21: i32 = 5; false }; let _ = v20(4u8); let _ = v20(4); (0usize, Some(P { a: D(8), b: 8, c: D(18) })) } else { let mut v22: usize = 1usize; (6usize, None::<P>) }); P { a: D(3), b: 3, c: D(13) } }) }; let _ = v14(1u8); let _ = v14(6);
    5
}
fn f3(a0: i32, a1: bool) -> D {
    let mut v24: bool = a1;
    v24 = v24;
    v24 = a1;
    show!(((2u8 + once(|| 0u8)) % 60));
    let mut v34: i32 = (match pick(v24, (if true { let v27: Vec<Vec<u8>> = ({ let mut v25: Vec<Vec<u8>> = Vec::new(); v25.push(({ let mut v26: Vec<u8> = Vec::new(); v26.push(pick(v24, 4u8, 2u8)); v26 })); v25 }); v24 = (((4usize) as i32) == ((2 + 0) % 60)); E::A(D(3)) } else { E::B(7, true) }), (match E::B(4, false) { E::A(v28) => E::A(D(6)), E::B(v29, v30) if v30 => E::A(D(0)), _ => E::B(7, true) })) { E::A(v31) => 2, E::B(v32, v33) if v33 => a0, _ => a0 });
    let mut v35: Option<(P, bool)> = Some(((if false { show!(once(|| v24)); if a1 { return app(|_| D(3), 8u8); } P { a: D(8), b: 8, c: D(18) } } else { P { a: D(5), b: 5, c: D(15) } }), true));
    D(3)
}
fn f4(a0: i32, a1: &'static str, a2: Option<u8>) -> P {
    let v40 = |v39: u8| { ((match Some("yy") { Some(v41) => true, None => true }), pick(true, 6u8, v39)) }; let _ = v40(0u8); let _ = v40(1);
    show!(((if false { let mut v42: usize = ((0usize + ({ ((1u8) as usize) })) % 60); if ({ true }) { return P { c: D(1), b: 1u8, a: D(5) }; } 0u8 } else { let mut v43: D = D(((0u8 + 5u8) % 60)); show!(true); 1u8 }) * 2u8 % 20));
    P { a: D(6), b: 6, c: D(16) }
}
fn f5(a0: (E, D)) -> Vec<E> {
    let mut v54: E = ({ show!((match once(|| Some("yy")) { Some(v49) => ((((6 + 5) % 60) + ((1 + 1) % 60)) % 60), None => 7 })); let mut v50: &'static str = p("x"); (match E::A(D(5)) { E::A(v51) => E::C, E::B(v52, v53) if v53 => E::B(1, false), _ => E::C }) });
    Vec::<E>::new()
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(None::<D>, pick(false, "", ""), P { a: D(4), b: 4, c: D(14) });
    show!("f1"); let _ = f1(Some(D(2)), pick(true, "", "yy"), P { a: D(7), b: 7, c: D(17) });
    show!("f1"); let _ = f1(Some(D(7)), (match E::A(D(3)) { E::A(v10) => "x", E::B(v11, v12) if v12 => "yy", _ => "yy" }), P { a: D(0), b: 0, c: D(10) });
    show!("f1"); let _ = f1(None::<D>, (if true { let _ = Vec::<bool>::new(); "yy" } else { "" }), P { a: D(6), b: 6, c: D(16) });
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(f2(), (true || true));
    show!("f3"); let _ = f3(((1u8) as i32), false);
    show!("f3"); let _ = f3((if false { let mut v36: Vec<&'static str> = Vec::<&'static str>::new(); 6 } else { let v37: u8 = 2u8; if false { let v38: Option<(P, u8)> = Some((P { a: D(7), b: 7, c: D(17) }, 6u8)); } 2 }), false);
    show!("f3"); let _ = f3(((4usize) as i32), false);
    show!("f4"); let _ = f4((match Some(8usize) { Some(v44) => 0, None => 1 }), "x", Some(6u8));
    show!("f4"); let _ = f4((if true { 3 } else { 2 }), "x", Some(5u8));
    show!("f4"); let _ = f4((match E::B(1, false) { E::A(v45) => 7, E::B(v46, v47) if v47 => 6, _ => 3 }), "", Some(0u8));
    show!("f4"); let _ = f4((match Some(Some(false)) { Some(v48) => 5, None => 5 }), "yy", None::<u8>);
    show!("f5"); let _ = f5((E::A(D(3)), D(3)));
    show!("f5"); let _ = f5((E::C, D(5)));
    show!("f5"); let _ = f5((E::C, D(7)));
    show!("f5"); let _ = f5((E::B(4, false), D(2)));
}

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
fn f0(a0: bool, a1: Option<&'static str>, a2: E) -> (u8, E) {
    show!(pick(a0, (6 as usize), 3usize));
    (5u8, E::B(4, false))
}
fn f1() -> E {
    let mut v16: Option<E> = ({ if pick((match E::B(7, true) { E::A(v3) => false, E::B(v4, v5) if v5 => true, _ => true }), (match Some(P { a: D(2), b: 2, c: D(12) }) { Some(v6) => true, None => false }), (match E::C { E::A(v7) => false, E::B(v8, v9) if v9 => false, _ => true })) { if (match None::<u8> { Some(v10) => true, None => true }) { let mut v11: u8 = 3u8; } else { if let Some(v12) = Some(D(8)) { let mut v13: u8 = 7u8;
    if false { let _ = v12;
    let mut v14: u8 = v13; } else { show!(false); } } }
    let v15: (D, &'static str) = (D(7), "x"); } Some(E::A(D(0))) });
    E::A(D(3))
}
fn f2(a0: &'static str) -> Option<u8> {
    (match Some(P { a: D(6), b: 6, c: D(16) }) { Some(v17) => (match E::B(7, true) { E::A(v18) => Some(2u8), E::B(v19, v20) if v20 => None::<u8>, _ => Some(4u8) }), None => Some(4u8) })
}
fn f3(a0: i32, a1: u8, a2: P) -> (&'static str, D) {
    let mut v21: D = (if ((pick(false, false, false)) && true) { D(6) } else { D(7) });
    ("", D(5))
}
fn f4(a0: (bool, D), a1: Option<u8>, a2: i32) -> Vec<usize> {
    let mut v29: D = pick(pick(app(|_| true, 3u8), ((1u8) < (3u8)), (match E::A(D(0)) { E::A(v26) => true, E::B(v27, v28) if v28 => false, _ => false })), D(size(D(5))), D(({ 7u8 })));
    ({ let mut v30: Vec<usize> = Vec::new(); v30.push(((0usize) * 5usize % 20)); v30 })
}
fn f5(a0: u8) -> u8 {
    let v35: usize = (match app(|_| E::B(2u8, false), 7u8) { E::A(v31) => (((5usize) as i32) as usize), E::B(v32, v33) if v33 => once(|| ((1usize + 4usize) % 60)), _ => ({ (match Some(4usize) { Some(v34) => v34, None => 6usize }) }) });
    let mut v48: bool = ({ show!(a0); show!((match once(|| ({ let mut v41: bool = (match (Some(7u8)).map(|v36| v35) { Some(v37) => !(match E::B(4, false) { E::A(v38) => false, E::B(v39, v40) if v40 => v40, _ => false }), None => ({ (8 == 2) }) }); Some("") })) { Some(v42) => ((v35 + v35) % 60), None => ({ if pick(true, (a0 < (5u8)), (false && true)) { let mut v43: u8 = a0;
    v43 = (v43 + (D(7)).get()) % 50; } show!((match pick(false, Some(D(1)), None::<D>) { Some(v44) => ({ for v45 in 0..2u8 { let v46: bool = false;
    let _ = Some(D(8)); } if let Some(v47) = Some(5usize) { if true { return 4u8; } } "" }), None => "yy" })); 3usize }) })); true });
    1u8
}
fn main() {
    show!("f0"); let _ = f0((match Some(D(1)) { Some(v1) => true, None => true }), Some(""), E::A(D(6)));
    show!("f0"); let _ = f0((0 == 3), None::<&'static str>, E::A(D(3)));
    show!("f0"); let _ = f0(!true, (match None::<usize> { Some(v2) => None::<&'static str>, None => Some("x") }), E::B(7, true));
    show!("f0"); let _ = f0(app(|_| false, 5u8), Some("yy"), E::B(1, false));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(app(|_| "x", 4u8));
    show!("f2"); let _ = f2(pick(false, "", "yy"));
    show!("f2"); let _ = f2((if false { show!(8u8); show!(2u8); "yy" } else { "yy" }));
    show!("f2"); let _ = f2(pick(false, "", "yy"));
    show!("f3"); let _ = f3(1, (P { a: D(2), b: 2, c: D(12) }).b, P { a: D(6), b: 6, c: D(16) });
    show!("f3"); let _ = f3((match E::A(D(3)) { E::A(v22) => 6, E::B(v23, v24) if v24 => 1, _ => 6 }), 7u8, P { a: D(2), b: 2, c: D(12) });
    show!("f3"); let _ = f3(((5usize) as i32), 0u8, P { a: D(5), b: 5, c: D(15) });
    show!("f3"); let _ = f3((match None::<Option<bool>> { Some(v25) => 2, None => 2 }), 3u8, P { a: D(8), b: 8, c: D(18) });
    show!("f4"); let _ = f4((true, D(4)), None::<u8>, 5);
    show!("f4"); let _ = f4((false, D(0)), None::<u8>, 5);
    show!("f4"); let _ = f4((true, D(8)), Some(5u8), 3);
    show!("f4"); let _ = f4((false, D(0)), None::<u8>, 4);
    show!("f5"); let _ = f5((match E::B(4, false) { E::A(v49) => 3u8, E::B(v50, v51) if v51 => 1u8, _ => 7u8 }));
    show!("f5"); let _ = f5(risk(1u8));
    show!("f5"); let _ = f5((P { a: D(8), b: 8, c: D(18) }).b);
    show!("f5"); let _ = f5(((7u8 + 3u8) % 60));
}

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
fn f0(a0: P) -> Option<D> {
    let v2: D = (if ({ true }) { mk(pick(false, 6u8, 3u8)) } else { let v1: E = E::C; D(7) });
    None::<D>
}
fn f1() -> E {
    app(|_| E::A(D(3)), 4u8)
}
fn f2() -> bool {
    let mut v3: u8 = p(pick((false || false), 3u8, 4u8));
    true
}
fn f3() -> (&'static str, usize) {
    if !true { return ("", 7usize); }
    ("", 6usize)
}
fn f4(a0: &'static str, a1: D, a2: Option<bool>) -> E {
    let v5 = |v4: u8| { let _ = E::A((if (8 < 2) { if (match (match Some(P { a: D(8), b: 8, c: D(18) }) { Some(v6) => a2, None => a2 }) { Some(v7) => v7, None => (if false { false } else { true }) }) { let _ = ({ let mut v8: Vec<P> = Vec::new(); v8.push(P { c: (if false { D(2) } else { D(7) }), b: v4, a: mk(4u8) }); v8 }); } else {  } let mut v9: &'static str = a0; mk(5u8) } else { let mut v39: D = (match E::B((P { a: D(7), b: 7, c: D(17) }).b, (if true { show!(a0); let mut v24: u8 = ((p(v4) + (if ((1usize) < (0usize)) { let v11 = |v10: u8| { let v13 = |v12: u8| { a0 }; let _ = v13(7u8); let _ = v13(4); mk(((4u8) * 5u8 % 20)) }; let _ = v11(2u8); let _ = v11(1); let v23: bool = (if f2() { let mut v14: usize = a0.len(); let mut v22: usize = app(|_| ({ let v15: u8 = v4; let v21: Vec<&'static str> = (match (match (Some(8u8)).map(|v16| true) { Some(v17) => a2, None => Some(true) }) { Some(v18) => ({ let mut v19: Vec<&'static str> = Vec::new(); v19.push(a0); v19 }), None => ({ let mut v20: Vec<&'static str> = Vec::new(); v20.push(p("")); v20 }) }); v14 }), 5u8); f2() } else { app(|_| app(|_| true, 1u8), 3u8) }); v4 } else { ((7usize) as u8) })) % 60); false } else { let v25: u8 = v4; let mut v26: u8 = v4; true })) { E::A(v27) => ({ show!((if (if (false || false) { f2() } else { show!(risk(((((v4 + v4) % 60) + v4) % 60))); let mut v35: Vec<(E, usize)> = ({ let mut v30: Vec<(E, usize)> = Vec::new(); v30.push((E::B(6u8, true), (if true { show!(p("x")); show!((match Some((match E::A(D(3)) { E::A(v31) => E::B(1, false), E::B(v32, v33) if v33 => E::C, _ => E::C })) { Some(v34) => v4, None => v4 })); 1usize } else { 6usize }))); v30 }); (match E::A(D(6)) { E::A(v36) => true, E::B(v37, v38) if v38 => v38, _ => false }) }) { a0.len() } else { (((1usize) as i32) as usize) })); ({ D(8) }) }), E::B(v28, v29) if v29 => mk(risk(v4)), _ => mk(4u8) }); for v40 in 0..4u8 { let mut v47: u8 = ({ let _ = E::A(pick(((1u8) < v40), D(v40), (match E::A(D(3)) { E::A(v41) => D(2), E::B(v42, v43) if v43 => D(7), _ => D(0) }))); (match E::A(D(0)) { E::A(v44) => P { a: D(1), b: 1, c: D(11) }, E::B(v45, v46) if v46 => P { a: D(2), b: 2, c: D(12) }, _ => P { a: D(0), b: 0, c: D(10) } }).b });
    for v48 in 0..3u8 { let _ = pick(((2u8) < v4), Vec::<usize>::new(), Vec::<usize>::new()); } } D(2) })); for v49 in 0..2u8 { let mut v50: Vec<u8> = Vec::<u8>::new();
if true { continue }     let mut v51: bool = false; } 7u8 }; let _ = v5(5u8); let _ = v5(5);
    E::C
}
fn f5(a0: Vec<&'static str>, a1: E) -> usize {
    once(|| ((8usize) * 2usize % 20))
}
fn main() {
    show!("f0"); let _ = f0(P { c: D(8), b: 3u8, a: D(7) });
    show!("f0"); let _ = f0(P { c: D(2), b: 5u8, a: D(6) });
    show!("f0"); let _ = f0(P { c: D(5), b: 7u8, a: D(2) });
    show!("f0"); let _ = f0(P { c: D(3), b: 4u8, a: D(8) });
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4("x", (P { a: D(5), b: 5, c: D(15) }).a, Some(false));
    show!("f4"); let _ = f4(p(""), app(|_| D(8), 8u8), Some(true));
    show!("f4"); let _ = f4(p(""), mk(5u8), Some(true));
    show!("f4"); let _ = f4(pick(false, "yy", "x"), D(0), None::<bool>);
    show!("f5"); let _ = f5((match E::A(D(6)) { E::A(v52) => Vec::<&'static str>::new(), E::B(v53, v54) if v54 => Vec::<&'static str>::new(), _ => Vec::<&'static str>::new() }), E::B(7, true));
    show!("f5"); let _ = f5(Vec::<&'static str>::new(), app(|_| E::C, 3u8));
    show!("f5"); let _ = f5(({ let mut v55: Vec<&'static str> = Vec::new(); v55.push("yy"); v55 }), E::A(D(2)));
    show!("f5"); let _ = f5(Vec::<&'static str>::new(), ({ E::A(D(0)) }));
}

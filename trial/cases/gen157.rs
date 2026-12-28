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
fn f0(a0: Vec<u8>, a1: Vec<&'static str>) -> u8 {
    (((3 + 7) % 60) as u8)
}
fn f1() -> Option<&'static str> {
    ((None::<u8>).map(|v10| v10)).map(|v9| "")
}
fn f2(a0: Vec<u8>, a1: E, a2: usize) -> P {
    let v12: u8 = (if ({ false }) { None::<D> } else { let mut v11: usize = a2; Some(D(2)) }).more();
    if ((6usize) == a2) { return P { c: D(2), b: v12, a: D(8) }; }
    P { a: D(0), b: 0, c: D(10) }
}
fn f3(a0: Option<E>, a1: bool, a2: bool) -> bool {
    let v26 = |v25: u8| { let _ = Vec::<bool>::new(); E::C }; let _ = v26(6u8); let _ = v26(3);
    a1
}
fn f4(a0: &'static str) -> P {
    let mut v27: D = mk(size(app(|_| D(2), 6u8)));
    let mut v28: D = v27;
    if (if true { false } else { let _ = P { c: v28, b: 6u8, a: D(3) }; false }) { return P { a: D(4), b: 4, c: D(14) }; }
    P { a: D(1), b: 1, c: D(11) }
}
fn f5(a0: u8) -> usize {
    if let Some(v30) = Some(a0) { let mut v31: Option<D> = Some(D(7));
    if true { return 4usize; } }
    5usize
}
fn main() {
    show!("f0"); let _ = f0(({ let mut v1: Vec<u8> = Vec::new(); v1.push(6u8); v1 }), ({ let mut v2: Vec<&'static str> = Vec::new(); v2.push("yy"); v2 }));
    show!("f0"); let _ = f0(({ let mut v3: Vec<u8> = Vec::new(); v3.push(6u8); v3 }), (match E::C { E::A(v4) => Vec::<&'static str>::new(), E::B(v5, v6) if v6 => Vec::<&'static str>::new(), _ => Vec::<&'static str>::new() }));
    show!("f0"); let _ = f0(pick(false, Vec::<u8>::new(), Vec::<u8>::new()), Vec::<&'static str>::new());
    show!("f0"); let _ = f0(({ let mut v7: Vec<u8> = Vec::new(); v7.push(8u8); v7 }), ({ let mut v8: Vec<&'static str> = Vec::new(); v8.push(""); v8 }));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(({ let mut v13: Vec<u8> = Vec::new(); v13.push(0u8); v13 }), pick(true, E::C, E::C), 2usize);
    show!("f2"); let _ = f2((match E::B(7, true) { E::A(v14) => Vec::<u8>::new(), E::B(v15, v16) if v16 => Vec::<u8>::new(), _ => Vec::<u8>::new() }), E::C, 4usize);
    show!("f2"); let _ = f2((match E::C { E::A(v17) => Vec::<u8>::new(), E::B(v18, v19) if v19 => Vec::<u8>::new(), _ => Vec::<u8>::new() }), E::A(D(6)), 3usize);
    show!("f2"); let _ = f2(({ let mut v20: Vec<u8> = Vec::new(); v20.push(8u8); v20 }), ({ let mut v21: u8 = 5u8; for v22 in 0..3u8 { let mut v23: u8 = 2u8;
if true { continue }     let mut v24: (D, u8) = (D(8), 0u8); } E::B(7, true) }), 5usize);
    show!("f3"); let _ = f3(once(|| None::<E>), (true && true), true);
    show!("f3"); let _ = f3(Some(E::A(D(3))), (2 == 1), true);
    show!("f3"); let _ = f3(Some(E::A(D(6))), (7 == 7), false);
    show!("f3"); let _ = f3(Some(E::C), false, false);
    show!("f4"); let _ = f4(p(""));
    show!("f4"); let _ = f4(p("yy"));
    show!("f4"); let _ = f4((match None::<(i32, u8)> { Some(v29) => "yy", None => "" }));
    show!("f4"); let _ = f4(p("yy"));
    show!("f5"); let _ = f5(risk(8u8));
    show!("f5"); let _ = f5(((1u8 + 2u8) % 60));
    show!("f5"); let _ = f5(({ 2u8 }));
    show!("f5"); let _ = f5(risk(1u8));
}

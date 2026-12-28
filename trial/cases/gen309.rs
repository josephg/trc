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
fn f0(a0: P) -> Vec<i32> {
    let mut v1: &'static str = p("x");
    let v3 = |v2: u8| { let _ = ({ let _ = (if (2 == 0) { once(|| None::<D>) } else { let v4: Vec<Vec<&'static str>> = Vec::<Vec<&'static str>>::new(); let mut v5: (D, &'static str) = (D(1), ""); Some(D(7)) }); E::B(1, false) }); Vec::<i32>::new() }; let _ = v3(0u8); let _ = v3(2);
    Vec::<i32>::new()
}
fn f1(a0: usize) -> D {
    if (match E::A(D(6)) { E::A(v9) => false, E::B(v10, v11) if v11 => true, _ => false }) { return D(3u8); }
    for v12 in 0..2u8 { for v13 in 0..3u8 { if let Some(v26) = Some(({ show!((match (if !true { show!(p("yy")); ({ let v22: i32 = pick((((3 + 3) % 60) < (2 * 4 % 20)), (match E::A(D(8)) { E::A(v14) => (match Some(6usize) { Some(v17) => 0, None => 4 }), E::B(v15, v16) if v16 => (3 * 7 % 20), _ => 8 }), (match ({ show!(once(|| 5)); let mut v18: Option<Vec<i32>> = Some(Vec::<i32>::new()); E::B(4, false) }) { E::A(v19) => 1, E::B(v20, v21) if v21 => 1, _ => 5 })); E::A(D(3)) }) } else { show!(true); E::A(D(3)) }) { E::A(v23) => true, E::B(v24, v25) if v25 => false, _ => true })); Vec::<usize>::new() })) { let v28 = |v27: u8| { true }; let _ = v28(5u8); let _ = v28(2);
    let _ = D(5); }
if false { break }     let mut v29: Vec<&'static str> = Vec::<&'static str>::new(); }
    let mut v30: D = D(0); }
    D(3)
}
fn f2() -> u8 {
    (match Some(Vec::<D>::new()) { Some(v34) => once(|| 0u8), None => 5u8 })
}
fn f3(a0: E, a1: &'static str) -> (D, D) {
    if (match E::B(6u8, false) { E::A(v35) => !false, E::B(v36, v37) if v37 => v37, _ => !true }) { if pick((if false { true } else { let v38: (bool, Vec<u8>) = (false, Vec::<u8>::new()); true }), true, true) { let v39: D = D(4);
    if false { return (D(0), D(0)); } }
    show!(3u8); } else { let mut v40: Option<D> = Some(D(5)); }
    (D(6), D(0))
}
fn f4(a0: P) -> P {
    if pick(false, true, true) { let v43 = |v42: u8| { let _ = Some(D(0)); D(7) }; let _ = v43(8u8); let _ = v43(6); } else { let v44: usize = 6usize; }
    a0
}
fn f5(a0: &'static str, a1: u8, a2: Vec<P>) -> P {
    P { c: (if true { let mut v49: P = P { a: D(0), b: 0, c: D(10) }; D(1) } else { let v50: Vec<(i32, usize)> = Vec::<(i32, usize)>::new(); D(6) }), b: a1, a: D(3) }
}
fn main() {
    show!("f0"); let _ = f0(({ let _ = D(5); P { a: D(7), b: 7, c: D(17) } }));
    show!("f0"); let _ = f0((match E::C { E::A(v6) => P { a: D(4), b: 4, c: D(14) }, E::B(v7, v8) if v8 => P { a: D(1), b: 1, c: D(11) }, _ => P { a: D(2), b: 2, c: D(12) } }));
    show!("f0"); let _ = f0(P { c: D(5), b: 0u8, a: D(7) });
    show!("f0"); let _ = f0(P { c: D(8), b: 4u8, a: D(6) });
    show!("f1"); let _ = f1(((4usize + 8usize) % 60));
    show!("f1"); let _ = f1(6usize);
    show!("f1"); let _ = f1(((8u8) as usize));
    show!("f1"); let _ = f1((match E::C { E::A(v31) => 6usize, E::B(v32, v33) if v33 => 6usize, _ => 4usize }));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((match None::<u8> { Some(v41) => E::B(7, true), None => E::A(D(0)) }), "yy");
    show!("f3"); let _ = f3(E::A(D(0)), p("x"));
    show!("f3"); let _ = f3(E::A(D(7)), "");
    show!("f3"); let _ = f3(E::B(2u8, false), "yy");
    show!("f4"); let _ = f4(P { c: D(4), b: 0u8, a: D(5) });
    show!("f4"); let _ = f4(({ P { a: D(6), b: 6, c: D(16) } }));
    show!("f4"); let _ = f4((match E::B(4, false) { E::A(v45) => P { a: D(4), b: 4, c: D(14) }, E::B(v46, v47) if v47 => P { a: D(8), b: 8, c: D(18) }, _ => P { a: D(5), b: 5, c: D(15) } }));
    show!("f4"); let _ = f4((match None::<D> { Some(v48) => P { a: D(0), b: 0, c: D(10) }, None => P { a: D(7), b: 7, c: D(17) } }));
    show!("f5"); let _ = f5("", f2(), Vec::<P>::new());
    show!("f5"); let _ = f5(p(""), ((1usize) as u8), Vec::<P>::new());
    show!("f5"); let _ = f5(app(|_| "", 0u8), ({ show!(8); 3u8 }), Vec::<P>::new());
    show!("f5"); let _ = f5((if false { "x" } else { let v51: Option<bool> = Some(true); "yy" }), 4u8, Vec::<P>::new());
}

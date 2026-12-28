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
fn f0(a0: usize) -> (u8, E) {
    let mut v6: Vec<i32> = (if (match pick(false, Some(D(2)), Some(D(3))) { Some(v1) => true, None => false }) { let v3 = |v2: u8| { Vec::<i32>::new() }; let _ = v3(0u8); let _ = v3(7); Vec::<i32>::new() } else { let v4: Option<(bool, usize)> = Some((false, 5usize)); let v5: P = P { a: D(7), b: 7, c: D(17) }; Vec::<i32>::new() });
    (1u8, E::B(7, true))
}
fn f1(a0: E, a1: bool, a2: Option<usize>) -> Vec<u8> {
    let v32: &'static str = (if a1 { if let Some(v16) = (match a0 { E::A(v13) => once(|| None::<bool>), E::B(v14, v15) if v15 => None::<bool>, _ => pick(a1, Some(true), None::<bool>) }) { let v20: (&'static str, &'static str) = once(|| (match E::C { E::A(v17) => ("x", ""), E::B(v18, v19) if v19 => ("x", ""), _ => ("yy", "") })); } p("") } else { let mut v31: (P, Option<u8>) = ({ if ({ let mut v22: P = (match Some(a1) { Some(v21) => P { c: D(5), b: 2u8, a: D(6) }, None => P { c: D(3), b: 1u8, a: D(6) } }); let v30: &'static str = ({ let v24 = |v23: u8| { for v25 in 0..4u8 { let v27 = |v26: u8| { if a1 { let _ = (pick((match Some(D(0)) { Some(v28) => false, None => true }), ({ show!(v23); let _ = D(v26); 0 }), ((1usize) as i32)), P { a: D(0), b: 0, c: D(10) });
    show!(a1); } let mut v29: Option<E> = Some(E::C); a1 }; let _ = v27(8u8); let _ = v27(5);
if a1 { break } } Some(6u8) }; let _ = v24(6u8); let _ = v24(0); let _ = D(4); "yy" }); true }) { return Vec::<u8>::new(); } (P { a: D(3), b: 3, c: D(13) }, None::<u8>) }); "" });
    Vec::<u8>::new()
}
fn f2(a0: &'static str) -> usize {
    8usize
}
fn f3(a0: P, a1: (bool, u8), a2: bool) -> bool {
    (if a2 { let _ = E::B(4, false); true } else { let _ = E::B(4, false); a2 })
}
fn f4(a0: u8, a1: u8) -> u8 {
    let _ = pick((((4u8) * 7u8 % 20) < a1), D(0), D(8));
    a1
}
fn f5() -> Option<u8> {
    if (None::<bool>)? { return pick(true, Some(2u8), None::<u8>); }
    let _ = ({ let mut v42: i32 = 7; once(|| once(|| (E::B(1, false), D(5)))) });
    let mut v44: u8 = pick(!(false && false), ((match Some(Vec::<u8>::new()) { Some(v43) => 3u8, None => 6u8 }) * 5u8 % 20), 6u8);
    let _ = pick((match E::B(7u8, false) { E::A(v45) => pick(false, true, false), E::B(v46, v47) if v47 => once(|| v47), _ => f3(P { a: D(0), b: 0, c: D(10) }, (true, 2u8), true) }), D(((v44 + v44) % 60)), (match (Some(E::B(7, true)))? { E::A(v48) => v48, E::B(v49, v50) if v50 => (if v50 { for v51 in 0..4u8 { show!(((p(3)) < (((match E::B(7, true) { E::A(v52) => 6, E::B(v53, v54) if v54 => 4, _ => 7 }) + 0) % 60)));
    show!(3usize); } D(0) } else { D(8) }), _ => D(8) }));
    Some(7u8)
}
fn main() {
    show!("f0"); let _ = f0((match E::A(D(0)) { E::A(v7) => 2usize, E::B(v8, v9) if v9 => 1usize, _ => 7usize }));
    show!("f0"); let _ = f0(((8u8) as usize));
    show!("f0"); let _ = f0((match Some(D(6)) { Some(v10) => 3usize, None => 0usize }));
    show!("f0"); let _ = f0((if true { if true { for v11 in 0..2u8 { show!("x");
    let _ = Vec::<D>::new(); }
    let _ = (true, D(7)); } else { if false { show!(4u8);
    let v12: D = D(0); } else { let _ = D(1); } } 3usize } else { 7usize }));
    show!("f1"); let _ = f1(once(|| E::A(D(3))), ((7usize) < (5usize)), None::<usize>);
    show!("f1"); let _ = f1((match Some(D(0)) { Some(v33) => E::C, None => E::B(1, false) }), false, Some(7usize));
    show!("f1"); let _ = f1(pick(false, E::C, E::A(D(0))), false, Some(1usize));
    show!("f1"); let _ = f1(E::B(4, false), ((6usize) == (6usize)), None::<usize>);
    show!("f2"); let _ = f2((match E::B(1, false) { E::A(v34) => "yy", E::B(v35, v36) if v36 => "x", _ => "" }));
    show!("f2"); let _ = f2("yy");
    show!("f2"); let _ = f2((if true { let mut v37: (u8, i32) = (5u8, 5); "yy" } else { let mut v38: Option<Option<&'static str>> = Some(None::<&'static str>); show!(true); "x" }));
    show!("f2"); let _ = f2(app(|_| "", 4u8));
    show!("f3"); let _ = f3(P { c: D(5), b: 6u8, a: D(1) }, (false, 1u8), true);
    show!("f3"); let _ = f3(P { c: D(0), b: 7u8, a: D(0) }, (true, 6u8), true);
    show!("f3"); let _ = f3(P { a: D(2), b: 2, c: D(12) }, ({ let mut v39: u8 = 5u8; for v40 in 0..2u8 { let _ = D(5);
    show!(1usize); } (false, 2u8) }), true);
    show!("f3"); let _ = f3(P { c: D(5), b: 4u8, a: D(7) }, (true, 6u8), true);
    show!("f4"); let _ = f4(p(5u8), ((8u8) * 4u8 % 20));
    show!("f4"); let _ = f4(app(|_| 2u8, 1u8), ({ if false { let v41: P = P { a: D(4), b: 4, c: D(14) };
    show!(4); } 8u8 }));
    show!("f4"); let _ = f4(pick(false, 1u8, 1u8), 6u8);
    show!("f4"); let _ = f4(((7usize) as u8), 3u8);
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

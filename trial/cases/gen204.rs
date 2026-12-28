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
fn f0(a0: (bool, D), a1: Option<bool>) -> &'static str {
    let mut v9: P = pick((match E::B(7u8, true) { E::A(v1) => (match E::C { E::A(v4) => true, E::B(v5, v6) if v6 => true, _ => false }), E::B(v2, v3) if v3 => ({ false }), _ => (false && true) }), ({ let v7: Vec<D> = Vec::<D>::new(); let v8: D = D(0); P { a: D(0), b: 0, c: D(10) } }), P { a: D(7), b: 7, c: D(17) });
    "yy"
}
fn f1(a0: P) -> Vec<E> {
    if (true && false) { return Vec::<E>::new(); }
    Vec::<E>::new()
}
fn f2() -> &'static str {
    let v16 = |v15: u8| { if ({ true }) { if (true || true) { let _ = P { c: (if ((2usize) < (6usize)) { (P { a: D(2), b: 2, c: D(12) }).c } else { D(0u8) }), b: v15, a: (match E::B(7, true) { E::A(v17) => (match E::C { E::A(v20) => D(8), E::B(v21, v22) if v22 => D(1), _ => D(3) }), E::B(v18, v19) if v19 => pick(v19, D(0), D(7)), _ => D(5) }) };
    let v24 = |v23: u8| { let mut v25: i32 = ((5 + ((7usize) as i32)) % 60); if true { if true { let _ = Some(2usize);
    let mut v26: Option<i32> = Some(5); } else { let v28 = |v27: u8| { show!(true); "" }; let _ = v28(3u8); let _ = v28(3); }
    show!("yy"); } else { let mut v29: Vec<Option<D>> = Vec::<Option<D>>::new(); } (D(1), "x") }; let _ = v24(4u8); let _ = v24(6); } else { let _ = (D(4), 7u8); }
    let _ = Vec::<P>::new(); } else { let _ = D(7); } show!(3usize); D(1) }; let _ = v16(2u8); let _ = v16(8);
    "yy"
}
fn f3(a0: bool, a1: bool, a2: (&'static str, usize)) -> bool {
    let v31 = |v30: u8| { show!(p(8)); let mut v33: D = ({ let v32: Option<u8> = Some(2u8); D(6) }); D(0) }; let _ = v31(6u8); let _ = v31(4);
    a1
}
fn f4() -> usize {
    let _ = ({ Some(D(5)) });
    let v39 = |v38: u8| { v38 }; let _ = v39(0u8); let _ = v39(3);
    let v41 = |v40: u8| { show!(app(|_| v40, 5u8)); let v51: i32 = (({ let _ = Some((match ({ let _ = (if (v40 == (6u8)) { show!((match (if (match E::C { E::A(v42) => true, E::B(v43, v44) if v44 => true, _ => false }) { let _ = D(5); for v45 in 0..2u8 { let v46: i32 = 3; } E::B(7, true) } else { E::C }) { E::A(v47) => false, E::B(v48, v49) if v49 => true, _ => false })); Vec::<i32>::new() } else { Vec::<i32>::new() }); Some(true) }) { Some(v50) => P { a: D(8), b: 8, c: D(18) }, None => P { a: D(3), b: 3, c: D(13) } })); 8u8 }) as i32); Vec::<D>::new() }; let _ = v41(6u8); let _ = v41(7);
    5usize
}
fn f5(a0: Option<bool>, a1: &'static str, a2: bool) -> P {
    show!(pick(((match E::B(4, false) { E::A(v52) => true, E::B(v53, v54) if v54 => a2, _ => a2 }) || (false || false)), (if once(|| a2) { once(|| 7u8) } else { let _ = D(1); 2u8 }), 8u8));
    P { a: D(0), b: 0, c: D(10) }
}
fn main() {
    show!("f0"); let _ = f0(({ let _ = None::<i32>; show!(7usize); (false, D(5)) }), None::<bool>);
    show!("f0"); let _ = f0((false, D(2)), Some(true));
    show!("f0"); let _ = f0(pick(true, (true, D(5)), (true, D(3))), Some(false));
    show!("f0"); let _ = f0((match E::A(D(3)) { E::A(v10) => (true, D(2)), E::B(v11, v12) if v12 => (false, D(6)), _ => (false, D(8)) }), None::<bool>);
    show!("f1"); let _ = f1((match Some(Vec::<i32>::new()) { Some(v13) => P { a: D(0), b: 0, c: D(10) }, None => P { a: D(8), b: 8, c: D(18) } }));
    show!("f1"); let _ = f1(P { c: D(3), b: 7u8, a: D(4) });
    show!("f1"); let _ = f1((match Some(1) { Some(v14) => P { a: D(2), b: 2, c: D(12) }, None => P { a: D(0), b: 0, c: D(10) } }));
    show!("f1"); let _ = f1(P { c: D(1), b: 1u8, a: D(0) });
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(pick(true, true, true), true, ("x", 0usize));
    show!("f3"); let _ = f3((if false { let v34: usize = 1usize; false } else { true }), true, ("", 2usize));
    show!("f3"); let _ = f3((if true { if true { show!(2u8);
    let _ = D(3); } true } else { true }), false, ("yy", 2usize));
    show!("f3"); let _ = f3((match E::A(D(3)) { E::A(v35) => true, E::B(v36, v37) if v37 => v37, _ => true }), true, ("", 1usize));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((if false { show!(5usize); Some(true) } else { if true { show!(3u8);
    let _ = (true, 0u8); } for v55 in 0..2u8 { show!(true);
if true { break }     show!(8u8); } Some(true) }), "x", true);
    show!("f5"); let _ = f5(Some(false), app(|_| "x", 4u8), false);
    show!("f5"); let _ = f5(once(|| Some(true)), app(|_| "x", 5u8), true);
    show!("f5"); let _ = f5(None::<bool>, once(|| "x"), false);
}

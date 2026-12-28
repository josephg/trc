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
fn f0(a0: (E, D), a1: &'static str) -> usize {
    let v2 = |v1: u8| { P { c: (if false { D(2) } else { let v4 = |v3: u8| { for v5 in 0..4u8 { show!(v1);
    let mut v7: D = (match Some(8usize) { Some(v6) => D(8), None => D(5) }); } if false { let _ = E::A(D(6));
    if true { let _ = (false, E::B(1, false));
    show!(true); } } else { let v8: Vec<P> = Vec::<P>::new(); } v1 }; let _ = v4(7u8); let _ = v4(6); let _ = Vec::<&'static str>::new(); D(6) }), b: 2u8, a: D(1) } }; let _ = v2(0u8); let _ = v2(1);
    0usize
}
fn f1(a0: &'static str, a1: bool, a2: Vec<E>) -> i32 {
    let v15: Option<i32> = (if ((pick(a1, false, a1)) && a1) { let v14: P = P { c: (match Some(Vec::<u8>::new()) { Some(v12) => (match Some(5usize) { Some(v13) => D(6), None => D(7) }), None => D(3) }), b: 4u8, a: D(7) }; Some(7) } else { None::<i32> });
    4
}
fn f2(a0: D, a1: &'static str) -> &'static str {
    let mut v19: Option<u8> = Some(({ P { a: D(1), b: 1, c: D(11) } }).b);
    let mut v28: (i32, (i32, bool)) = (if ((2 as usize) == (5usize)) { if let Some(v20) = Some(Vec::<u8>::new()) { let v22 = |v21: u8| { let v23: D = D(3); 3 }; let _ = v22(5u8); let _ = v22(7);
    for v24 in 0..2u8 { let _ = D(2);
if true { break }     show!(false); } } let v25: P = P { a: D(8), b: 8, c: D(18) }; (7, (6, true)) } else { if true { let mut v26: bool = false;
    let mut v27: Option<Option<&'static str>> = Some(Some("x")); } let _ = None::<&'static str>; (4, (2, true)) });
    a1
}
fn f3() -> (usize, &'static str) {
    pick((match E::B(7, true) { E::A(v31) => false, E::B(v32, v33) if v33 => true, _ => true }), (2usize, "x"), (2usize, ""))
}
fn f4() -> &'static str {
    if (if true { let _ = (match (if (if true { false } else { let v34: u8 = 5u8; if ((match E::C { E::A(v35) => true, E::B(v36, v37) if v37 => v37, _ => true }) && true) { if false { return ""; }
    let mut v38: E = E::B(4, false); } else { if true { if let Some(v39) = Some(Vec::<usize>::new()) { let mut v40: (Vec<D>, D) = (Vec::<D>::new(), D(4));
    if true { return "yy"; } }
    if let Some(v41) = Some(E::C) {  } } else { let _ = None::<P>; } } false }) { let mut v42: D = D(8); let v43: u8 = 8u8; E::B(1, false) } else { let v44: bool = false; if let Some(v45) = Some(6u8) { show!(v45);
    if false { return ""; } } E::A(D(0)) }) { E::A(v46) => None::<E>, E::B(v47, v48) if v48 => Some(E::C), _ => None::<E> }); let mut v49: u8 = 0u8; true } else { if true { return "x"; } false }) { let mut v50: &'static str = "yy";
    let v52 = |v51: u8| { let _ = Vec::<D>::new(); "" }; let _ = v52(6u8); let _ = v52(7); }
    ""
}
fn f5(a0: D, a1: u8, a2: u8) -> &'static str {
    let mut v53: D = mk(a2);
    p("x")
}
fn main() {
    show!("f0"); let _ = f0((if false { let v10 = |v9: u8| { let _ = Some(true); show!(1usize); E::A(D(6)) }; let _ = v10(5u8); let _ = v10(1); let mut v11: E = E::B(7, true); (E::B(4, false), D(8)) } else { (E::C, D(2)) }), "x");
    show!("f0"); let _ = f0(({ show!(0u8); let _ = E::B(7, true); (E::C, D(0)) }), "");
    show!("f0"); let _ = f0(pick(true, (E::B(4, false), D(6)), (E::C, D(4))), "yy");
    show!("f0"); let _ = f0((E::C, D(4)), "x");
    show!("f1"); let _ = f1((match Some(Vec::<D>::new()) { Some(v16) => "", None => "" }), true, Vec::<E>::new());
    show!("f1"); let _ = f1(p("x"), (true || false), Vec::<E>::new());
    show!("f1"); let _ = f1("", ({ false }), Vec::<E>::new());
    show!("f1"); let _ = f1((if true { let _ = None::<bool>; show!(0usize); "" } else { let v18 = |v17: u8| { show!("yy"); D(1) }; let _ = v18(0u8); let _ = v18(0); "x" }), true, Vec::<E>::new());
    show!("f2"); let _ = f2(D(5u8), p("x"));
    show!("f2"); let _ = f2((P { a: D(4), b: 4, c: D(14) }).c, p(""));
    show!("f2"); let _ = f2((match None::<(u8, D)> { Some(v29) => D(4), None => D(2) }), "yy");
    show!("f2"); let _ = f2(D(0u8), (match None::<usize> { Some(v30) => "x", None => "x" }));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(mk(0u8), 7u8, 6u8);
    show!("f5"); let _ = f5(app(|_| D(6), 0u8), risk(4u8), 5u8);
    show!("f5"); let _ = f5(D(5u8), (D(5)).get(), 3u8);
    show!("f5"); let _ = f5(({ let mut v54: i32 = 1; let mut v55: (D, bool) = (D(7), true); D(4) }), 3u8, 2u8);
}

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
fn f0(a0: &'static str) -> u8 {
    (match pick(true, None::<Option<D>>, None::<Option<D>>) { Some(v1) => 3u8, None => 5u8 })
}
fn f1() -> u8 {
    let _ = (match ({ (match E::A(D(0)) { E::A(v3) => None::<i32>, E::B(v4, v5) if v5 => None::<i32>, _ => None::<i32> }) }) { Some(v6) => P { a: D(8), b: 8, c: D(18) }, None => P { a: D(1), b: 1, c: D(11) } });
    2u8
}
fn f2(a0: D) -> u8 {
    if pick(false, false, true) { if false { return 4u8; }
    let v7: D = D(2); }
    7u8
}
fn f3(a0: Vec<D>, a1: Vec<i32>) -> i32 {
    (match (match E::A(D(3)) { E::A(v9) => Some((3u8, 8u8)), E::B(v10, v11) if v11 => Some((8u8, 5u8)), _ => None::<(u8, u8)> }) { Some(v12) => 5, None => 6 })
}
fn f4(a0: D, a1: bool, a2: usize) -> Option<bool> {
    let v44: E = (if (match app(|_| E::A(D(0)), 8u8) { E::A(v19) => a1, E::B(v20, v21) if v21 => (false || true), _ => (match Some(Vec::<D>::new()) { Some(v22) => true, None => true }) }) { for v23 in 0..2u8 { for v24 in 0..3u8 { if let Some(v40) = ({ let _ = (match E::A(({ D(5) })) { E::A(v26) => P { c: v26, b: 8u8, a: D(0u8) }, E::B(v27, v28) if v28 => (match E::A(D(2)) { E::A(v29) => ({ let v33 = |v32: u8| { show!(p(4)); p("yy") }; let _ = v33(7u8); let _ = v33(8); P { a: D(8), b: 8, c: D(18) } }), E::B(v30, v31) if v31 => P { c: D(2), b: 6u8, a: D(6) }, _ => app(|_| P { a: D(4), b: 4, c: D(14) }, 2u8) }), _ => P { c: ({ let v35 = |v34: u8| { let v37 = |v36: u8| { let mut v38: D = (P { c: D(0), b: v23, a: D(8) }).a; (D(4), D(2)) }; let _ = v37(7u8); let _ = v37(6); Some("yy") }; let _ = v35(4u8); let _ = v35(1); let mut v39: &'static str = ""; D(0) }), b: 0u8, a: D(8) } }); Some(4u8) }).map(|v25| Some(7u8)) { let v42 = |v41: u8| { let mut v43: u8 = 3u8; a1 }; let _ = v42(0u8); let _ = v42(0); } } } E::B(7, true) } else { E::A(D(6)) });
    Some(true)
}
fn f5(a0: Option<&'static str>) -> Vec<E> {
    let mut v51: (D, Option<D>) = ({ let v47: D = D((((4usize) * 7usize % 20) as u8)); show!(({ pick((true && true), 3u8, (match E::A(D(3)) { E::A(v48) => 5u8, E::B(v49, v50) if v50 => 4u8, _ => 8u8 })) })); (D(3), None::<D>) });
    Vec::<E>::new()
}
fn main() {
    show!("f0"); let _ = f0(({ show!("yy"); "yy" }));
    show!("f0"); let _ = f0(({ let _ = Vec::<i32>::new(); let mut v2: D = D(1); "x" }));
    show!("f0"); let _ = f0(p("yy"));
    show!("f0"); let _ = f0(p("x"));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(({ D(0) }));
    show!("f2"); let _ = f2(D(8u8));
    show!("f2"); let _ = f2(D(1u8));
    show!("f2"); let _ = f2((match Some(6usize) { Some(v8) => D(6), None => D(1) }));
    show!("f3"); let _ = f3(({ let mut v13: Vec<D> = Vec::new(); v13.push(D(2)); v13 }), ({ let mut v14: Vec<i32> = Vec::new(); v14.push(3); v14 }));
    show!("f3"); let _ = f3((if false { Vec::<D>::new() } else { Vec::<D>::new() }), Vec::<i32>::new());
    show!("f3"); let _ = f3(({ let mut v15: Vec<D> = Vec::new(); v15.push(D(0)); v15 }), ({ let mut v16: Vec<i32> = Vec::new(); v16.push(0); v16 }));
    show!("f3"); let _ = f3((if true { let mut v17: &'static str = ""; Vec::<D>::new() } else { let v18: bool = true; Vec::<D>::new() }), Vec::<i32>::new());
    show!("f4"); let _ = f4(mk(7u8), (false || true), 0usize);
    show!("f4"); let _ = f4((match Some(6usize) { Some(v45) => D(6), None => D(6) }), false, 4usize);
    show!("f4"); let _ = f4((match None::<i32> { Some(v46) => D(8), None => D(7) }), false, 2usize);
    show!("f4"); let _ = f4((P { a: D(5), b: 5, c: D(15) }).c, once(|| true), 8usize);
    show!("f5"); let _ = f5((if true { Some("x") } else { if false { let mut v52: i32 = 4;
    let _ = None::<&'static str>; } let _ = E::B(1, false); Some("x") }));
    show!("f5"); let _ = f5((match Some(7) { Some(v53) => Some("x"), None => Some("") }));
    show!("f5"); let _ = f5(Some("yy"));
    show!("f5"); let _ = f5(({ let v55 = |v54: u8| { E::A(D(3)) }; let _ = v55(2u8); let _ = v55(1); Some("") }));
}

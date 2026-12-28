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
fn f0(a0: D, a1: E) -> u8 {
    let mut v5: (&'static str, (&'static str, usize)) = (match Some((match E::B(1, false) { E::A(v1) => E::A(D(3)), E::B(v2, v3) if v3 => a1, _ => E::A(D(0)) })) { Some(v4) => ("yy", ("yy", 8usize)), None => ("x", ("x", 0usize)) });
    6u8
}
fn f1(a0: Vec<D>, a1: (u8, i32), a2: i32) -> bool {
    pick(((7usize) < (0usize)), false, false)
}
fn f2(a0: &'static str, a1: i32) -> Vec<usize> {
    let v21: D = (match (match Some((P { a: D(7), b: 7, c: D(17) }, 1usize)) { Some(v19) => Some(D(8)), None => Some(D(3)) }) { Some(v20) => D(6), None => D(6) });
    Vec::<usize>::new()
}
fn f3() -> D {
    let mut v23: u8 = ((({ 2u8 }) + pick(pick(true, true, true), (P { a: D(0), b: 0, c: D(10) }).b, ({ 0u8 }))) % 60);
    let mut v26: (&'static str, u8) = ({ let mut v24: u8 = (Some(mk(v23))).more(); (if (match Some(E::A(D(6))) { Some(v25) => true, None => true }) { ("x", 8u8) } else { show!(""); ("yy", 2u8) }) });
    D(8)
}
fn f4() -> u8 {
    if let Some(v27) = ({ None::<i32> }) { let _ = ({ let mut v28: Vec<usize> = Vec::new(); v28.push(5usize); v28 });
    let _ = ({ if app(|_| true, 2u8) { return (P { a: D(4), b: 4, c: D(14) }).b; } if let Some(v29) = Some(E::A(D(3))) { let _ = Some(D(6));
    if false { let _ = v29;
    if let Some(v30) = Some(8u8) { let mut v31: (Option<u8>, Option<bool>) = (None::<u8>, Some(false));
    v31 = (Some(4u8), None::<bool>); } } else {  } } Some(D(2)) }); }
    0u8
}
fn f5(a0: u8, a1: bool) -> (&'static str, i32) {
    let mut v32: (Option<E>, D) = pick((((7u8) as usize) < (4usize)), (Some(E::B(4, false)), D(8)), (None::<E>, D(6)));
    ("x", 6)
}
fn main() {
    show!("f0"); let _ = f0((P { a: D(7), b: 7, c: D(17) }).a, E::A(D(3)));
    show!("f0"); let _ = f0(mk(5u8), ({ E::C }));
    show!("f0"); let _ = f0((match E::A(D(0)) { E::A(v6) => D(8), E::B(v7, v8) if v8 => D(3), _ => D(6) }), E::C);
    show!("f0"); let _ = f0(D(7u8), E::A(D(5)));
    show!("f1"); let _ = f1((match E::A(D(6)) { E::A(v9) => Vec::<D>::new(), E::B(v10, v11) if v11 => Vec::<D>::new(), _ => Vec::<D>::new() }), (2u8, 5), 3);
    show!("f1"); let _ = f1((match None::<(bool, &'static str)> { Some(v12) => Vec::<D>::new(), None => Vec::<D>::new() }), (5u8, 4), 3);
    show!("f1"); let _ = f1((match E::C { E::A(v13) => Vec::<D>::new(), E::B(v14, v15) if v15 => Vec::<D>::new(), _ => Vec::<D>::new() }), (1u8, 4), 2);
    show!("f1"); let _ = f1(({ let v17 = |v16: u8| { let _ = D(3); let _ = D(5); Vec::<i32>::new() }; let _ = v17(2u8); let _ = v17(6); let v18: D = D(8); Vec::<D>::new() }), (8u8, 8), 3);
    show!("f2"); let _ = f2("yy", (7 * 2 % 20));
    show!("f2"); let _ = f2("yy", ({ let mut v22: (P, &'static str) = (P { a: D(6), b: 6, c: D(16) }, "x"); show!(true); 7 }));
    show!("f2"); let _ = f2(p(""), ((8usize) as i32));
    show!("f2"); let _ = f2(p("yy"), 8);
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(((1usize) as u8), (match Some(D(4)) { Some(v33) => false, None => false }));
    show!("f5"); let _ = f5((match E::C { E::A(v34) => 0u8, E::B(v35, v36) if v36 => 3u8, _ => 8u8 }), false);
    show!("f5"); let _ = f5((P { a: D(5), b: 5, c: D(15) }).b, true);
    show!("f5"); let _ = f5((match E::C { E::A(v37) => 0u8, E::B(v38, v39) if v39 => 7u8, _ => 3u8 }), false);
}

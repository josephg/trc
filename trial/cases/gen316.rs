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
fn f0(a0: Option<E>, a1: D, a2: D) -> bool {
    show!(pick(({ if ((pick(true, false, true)) && (match None::<Vec<P>> { Some(v1) => true, None => false })) {  } !true }), (match Some(a1) { Some(v2) => "", None => "" }), "yy"));
    false
}
fn f1(a0: u8) -> usize {
    show!((({ 8 }) * 4 % 20));
    let mut v27: D = (match E::A(D(5)) { E::A(v7) => v7, E::B(v8, v9) if v9 => (if v9 { pick(true, D(1), D(8)) } else { let v10: (P, Option<&'static str>) = (app(|_| P { c: D(0), b: 1u8, a: D(2) }, 8u8), Some((if true { "x" } else { "x" }))); show!((p("x")).len()); (if false { for v11 in 0..3u8 { let v13 = |v12: u8| { let v15 = |v14: u8| { let _ = ({ show!(v9); Some((match None::<i32> { Some(v16) => "", None => "yy" })) }); (match (match E::C { E::A(v17) => E::B(7, true), E::B(v18, v19) if v19 => E::C, _ => E::B(7, true) }) { E::A(v20) => (match E::C { E::A(v23) => Vec::<D>::new(), E::B(v24, v25) if v25 => Vec::<D>::new(), _ => Vec::<D>::new() }), E::B(v21, v22) if v22 => Vec::<D>::new(), _ => Vec::<D>::new() }) }; let _ = v15(0u8); let _ = v15(7); Vec::<i32>::new() }; let _ = v13(0u8); let _ = v13(2);
if v9 { break }     let v26: Vec<Option<D>> = Vec::<Option<D>>::new(); } D(0) } else { D(3) }) }), _ => D(1) });
    2usize
}
fn f2() -> u8 {
    let _ = ({ let mut v30: Vec<bool> = Vec::new(); v30.push(!(!true)); v30 });
    4u8
}
fn f3() -> P {
    let v31: i32 = pick(!true, 4, 8);
    P { a: D(1), b: 1, c: D(11) }
}
fn f4(a0: D, a1: E, a2: u8) -> (u8, &'static str) {
    (a2, "x")
}
fn f5(a0: E, a1: bool) -> D {
    (match a0 { E::A(v33) => D(4u8), E::B(v34, v35) if v35 => D(1), _ => D(7) })
}
fn main() {
    show!("f0"); let _ = f0(Some(E::C), mk(0u8), D(5));
    show!("f0"); let _ = f0(Some(E::A(D(6))), once(|| D(3)), D(8));
    show!("f0"); let _ = f0(({ None::<E> }), mk(7u8), D(3));
    show!("f0"); let _ = f0(Some(E::C), (if false { let _ = D(3); if false { let v4 = |v3: u8| { E::C }; let _ = v4(1u8); let _ = v4(7);
    if true { let _ = D(4);
    for v5 in 0..3u8 { let _ = Vec::<bool>::new(); } } } D(3) } else { let mut v6: P = P { a: D(0), b: 0, c: D(10) }; D(1) }), D(2));
    show!("f1"); let _ = f1(5u8);
    show!("f1"); let _ = f1(p(1u8));
    show!("f1"); let _ = f1((match None::<Vec<bool>> { Some(v28) => 8u8, None => 3u8 }));
    show!("f1"); let _ = f1((match None::<u8> { Some(v29) => 0u8, None => 7u8 }));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(({ let mut v32: D = D(2); D(5) }), E::A(D(3)), 3u8);
    show!("f4"); let _ = f4((if false { D(0) } else { let _ = (0, 3); D(6) }), E::A(D(0)), 4u8);
    show!("f4"); let _ = f4(once(|| D(5)), ({ let _ = P { a: D(5), b: 5, c: D(15) }; E::A(D(0)) }), 7u8);
    show!("f4"); let _ = f4(pick(false, D(7), D(2)), E::C, 7u8);
    show!("f5"); let _ = f5(E::B(6u8, false), true);
    show!("f5"); let _ = f5(E::A(D(2)), app(|_| false, 1u8));
    show!("f5"); let _ = f5((if true { E::C } else { show!(3u8); E::A(D(3)) }), true);
    show!("f5"); let _ = f5((match Some(Some(true)) { Some(v36) => E::A(D(0)), None => E::B(7, true) }), false);
}

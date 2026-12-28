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
fn f0(a0: bool, a1: D) -> D {
    let mut v1: u8 = 8u8;
    if pick(true, false, true) { return (if false { a1 } else { D(8) }); }
    D((match E::C { E::A(v2) => 3u8, E::B(v3, v4) if v4 => v3, _ => 2u8 }))
}
fn f1(a0: E) -> (bool, i32) {
    for v8 in 0..4u8 { show!(3); }
    (false, 2)
}
fn f2(a0: (D, &'static str), a1: &'static str, a2: i32) -> P {
    P { c: once(|| D(0)), b: 1u8, a: D(2) }
}
fn f3(a0: Option<bool>, a1: Option<E>, a2: &'static str) -> Option<P> {
    let _ = (pick(app(|_| true, 5u8), Some(Vec::<E>::new()), Some(Vec::<E>::new())))?;
    if (({ false }) && false) { if true { return Some(P { a: D(1), b: 1, c: D(11) }); }
    let _ = ("x", false); }
    Some(P { a: D(5), b: 5, c: D(15) })
}
fn f4(a0: P, a1: usize) -> (i32, u8) {
    let mut v16: bool = (((pick(false, true, true)) || ((8u8) < (6u8))) || ((true && true) && true));
    v16 = ({ v16 });
    ((if v16 { v16 = true; 5 } else { 3 }), 5u8)
}
fn f5(a0: Option<D>, a1: u8, a2: u8) -> bool {
    if (if (if true { for v17 in 0..4u8 { show!(((app(|_| 3, 1u8)) * 3 % 20)); } false } else { true }) { if let Some(v18) = Some(5u8) { let _ = P { a: D(4), b: 4, c: D(14) };
    show!(""); } false } else { false }) { let v20 = |v19: u8| { "x" }; let _ = v20(4u8); let _ = v20(7);
    show!(true); }
    true
}
fn main() {
    show!("f0"); let _ = f0(!true, D(4u8));
    show!("f0"); let _ = f0((match Some(true) { Some(v5) => true, None => false }), D(0));
    show!("f0"); let _ = f0((if false { show!(2); let _ = P { a: D(1), b: 1, c: D(11) }; true } else { let v6: Vec<Option<D>> = Vec::<Option<D>>::new(); let _ = (6usize, 3u8); true }), D(8));
    show!("f0"); let _ = f0(false, (match Some(true) { Some(v7) => D(6), None => D(8) }));
    show!("f1"); let _ = f1(E::A(D(3)));
    show!("f1"); let _ = f1(E::B(4, false));
    show!("f1"); let _ = f1(E::A(D(1)));
    show!("f1"); let _ = f1((if true { show!(""); E::A(D(0)) } else { E::C }));
    show!("f2"); let _ = f2((D(8), "yy"), "x", 2);
    show!("f2"); let _ = f2(once(|| (D(8), "yy")), ({ let _ = D(0); let _ = Vec::<D>::new(); "" }), 0);
    show!("f2"); let _ = f2((D(0), ""), (match E::B(1, false) { E::A(v9) => "yy", E::B(v10, v11) if v11 => "x", _ => "x" }), 6);
    show!("f2"); let _ = f2((D(3), "x"), "x", 1);
    show!("f3"); let _ = f3(pick(true, None::<bool>, Some(true)), None::<E>, "");
    show!("f3"); let _ = f3((None::<u8>).map(|v12| false), None::<E>, "x");
    show!("f3"); let _ = f3(({ Some(true) }), Some(E::C), "x");
    show!("f3"); let _ = f3(None::<bool>, (match E::C { E::A(v13) => Some(E::A(D(3))), E::B(v14, v15) if v15 => None::<E>, _ => None::<E> }), "x");
    show!("f4"); let _ = f4(P { c: D(5), b: 1u8, a: D(0) }, 8usize);
    show!("f4"); let _ = f4(P { c: D(8), b: 5u8, a: D(0) }, 1usize);
    show!("f4"); let _ = f4(P { c: D(7), b: 4u8, a: D(2) }, 4usize);
    show!("f4"); let _ = f4(P { c: D(4), b: 8u8, a: D(8) }, 0usize);
    show!("f5"); let _ = f5(Some(D(7)), (P { a: D(4), b: 4, c: D(14) }).b, 3u8);
    show!("f5"); let _ = f5(Some(D(6)), pick(false, 8u8, 1u8), 0u8);
    show!("f5"); let _ = f5(pick(true, None::<D>, Some(D(8))), 1u8, 6u8);
    show!("f5"); let _ = f5(Some(D(7)), (match Some(2u8) { Some(v21) => v21, None => 2u8 }), 8u8);
}

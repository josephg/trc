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
fn f0() -> D {
    (P { c: D(3), b: 1u8, a: D(6) }).c
}
fn f1() -> Option<bool> {
    (match E::B(1, false) { E::A(v1) => Some(true), E::B(v2, v3) if v3 => Some(false), _ => Some(false) })
}
fn f2(a0: u8, a1: Vec<u8>) -> Option<bool> {
    ((Some(8u8)).map(|v5| v5)).map(|v4| false)
}
fn f3(a0: Vec<D>) -> u8 {
    show!((Some((P { a: D(8), b: 8, c: D(18) }).a)).more());
    let v10 = |v9: u8| { (match E::B(v9, false) { E::A(v11) => (P { a: D(7), b: 7, c: D(17) }).a, E::B(v12, v13) if v13 => D(2), _ => D(8) }) }; let _ = v10(1u8); let _ = v10(3);
    6u8
}
fn f4(a0: u8) -> (P, i32) {
    if (3 < 3) { return pick(true, (P { a: D(8), b: 8, c: D(18) }, 1), (P { a: D(2), b: 2, c: D(12) }, 8)); }
    let v19 = |v18: u8| { ({ Vec::<usize>::new() }) }; let _ = v19(4u8); let _ = v19(7);
    (P { a: D(7), b: 7, c: D(17) }, 4)
}
fn f5(a0: D, a1: bool) -> Option<D> {
    (Some(None::<D>))?
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(((8u8) * 4u8 % 20), ({ let mut v6: Vec<u8> = Vec::new(); v6.push(7u8); v6 }));
    show!("f2"); let _ = f2(app(|_| 8u8, 6u8), ({ let mut v7: Vec<u8> = Vec::new(); v7.push(2u8); v7 }));
    show!("f2"); let _ = f2(risk(3u8), ({ let mut v8: Vec<u8> = Vec::new(); v8.push(2u8); v8 }));
    show!("f2"); let _ = f2(((6u8 + 3u8) % 60), Vec::<u8>::new());
    show!("f3"); let _ = f3(once(|| Vec::<D>::new()));
    show!("f3"); let _ = f3(app(|_| Vec::<D>::new(), 3u8));
    show!("f3"); let _ = f3(({ let mut v14: Vec<D> = Vec::new(); v14.push(D(7)); v14 }));
    show!("f3"); let _ = f3((match E::C { E::A(v15) => Vec::<D>::new(), E::B(v16, v17) if v17 => Vec::<D>::new(), _ => Vec::<D>::new() }));
    show!("f4"); let _ = f4((match E::A(D(3)) { E::A(v20) => 8u8, E::B(v21, v22) if v22 => 6u8, _ => 4u8 }));
    show!("f4"); let _ = f4(risk(4u8));
    show!("f4"); let _ = f4(f3(Vec::<D>::new()));
    show!("f4"); let _ = f4((match E::C { E::A(v23) => 0u8, E::B(v24, v25) if v25 => 0u8, _ => 0u8 }));
    show!("f5"); let _ = f5((match Some((true, "yy")) { Some(v26) => D(4), None => D(0) }), false);
    show!("f5"); let _ = f5((match Some(Vec::<u8>::new()) { Some(v27) => D(1), None => D(7) }), true);
    show!("f5"); let _ = f5(app(|_| D(1), 8u8), (match E::B(1, false) { E::A(v28) => false, E::B(v29, v30) if v30 => v30, _ => false }));
    show!("f5"); let _ = f5(D(1u8), (match Some(D(2)) { Some(v31) => true, None => false }));
}

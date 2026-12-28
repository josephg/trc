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
fn f0(a0: Option<D>, a1: u8, a2: bool) -> bool {
    (match Some(E::B(1, false)) { Some(v1) => (match v1 { E::A(v2) => false, E::B(v3, v4) if v4 => true, _ => a2 }), None => true })
}
fn f1() -> Vec<D> {
    ({ Vec::<D>::new() })
}
fn f2(a0: D, a1: u8) -> (E, usize) {
    pick((a1 < a1), (E::B(4, false), 5usize), (E::A(D(3)), 6usize))
}
fn f3(a0: bool, a1: Vec<u8>, a2: (D, P)) -> P {
    (match (match Some(Vec::<u8>::new()) { Some(v9) => E::B(7, true), None => E::A(D(3)) }) { E::A(v10) => P { a: D(2), b: 2, c: D(12) }, E::B(v11, v12) if v12 => P { a: D(3), b: 3, c: D(13) }, _ => P { a: D(6), b: 6, c: D(16) } })
}
fn f4(a0: Option<u8>, a1: u8, a2: E) -> u8 {
    let mut v14: (u8, i32) = (a1, ((3u8) as i32));
    let v16 = |v15: u8| { 4usize }; let _ = v16(6u8); let _ = v16(3);
    let mut v20: (usize, Option<bool>) = (((if true { let mut v17: P = P { c: D(3), b: a1, a: D(1) }; 4 } else { v14 = (2u8, 7); let v19 = |v18: u8| { let _ = ("yy", false); D(8) }; let _ = v19(8u8); let _ = v19(5); 4 }) as usize), None::<bool>);
    a1
}
fn f5(a0: D) -> u8 {
    let _ = once(|| (3u8, (P { a: D(3), b: 3, c: D(13) }).c));
    let mut v29: Option<Option<u8>> = (Some(pick(false, 2u8, 8u8))).map(|v25| (match Some(P { a: D(3), b: 3, c: D(13) }) { Some(v26) => ({ let mut v28: Option<Option<u8>> = ({ (Some(5u8)).map(|v27| None::<u8>) }); Some(0u8) }), None => Some(v25) }));
    let mut v30: i32 = 1;
    let mut v31: &'static str = (if f0(Some(a0), (D(2)).eat(), f0(Some(D(8)), 0u8, true)) { "yy" } else { show!(true); "x" });
    0u8
}
fn main() {
    show!("f0"); let _ = f0(Some(D(0)), (match None::<Option<bool>> { Some(v5) => 3u8, None => 6u8 }), true);
    show!("f0"); let _ = f0(Some(D(5)), (match Some(3) { Some(v6) => 6u8, None => 2u8 }), true);
    show!("f0"); let _ = f0((match Some(Vec::<i32>::new()) { Some(v7) => Some(D(5)), None => None::<D> }), 5u8, false);
    show!("f0"); let _ = f0(Some(D(7)), (P { a: D(0), b: 0, c: D(10) }).b, true);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(pick(false, D(2), D(0)), 2u8);
    show!("f2"); let _ = f2((P { a: D(3), b: 3, c: D(13) }).a, ((8u8 + 3u8) % 60));
    show!("f2"); let _ = f2((if true { D(2) } else { let v8: D = D(2); D(3) }), 6u8);
    show!("f2"); let _ = f2(once(|| D(3)), risk(8u8));
    show!("f3"); let _ = f3(((3u8) < (7u8)), Vec::<u8>::new(), (D(2), P { a: D(4), b: 4, c: D(14) }));
    show!("f3"); let _ = f3((match Some(E::A(D(0))) { Some(v13) => false, None => true }), Vec::<u8>::new(), (D(5), P { a: D(8), b: 8, c: D(18) }));
    show!("f3"); let _ = f3((4 < 2), Vec::<u8>::new(), (D(3), P { a: D(0), b: 0, c: D(10) }));
    show!("f3"); let _ = f3((4 < 7), Vec::<u8>::new(), (D(7), P { a: D(3), b: 3, c: D(13) }));
    show!("f4"); let _ = f4((match E::C { E::A(v21) => Some(4u8), E::B(v22, v23) if v23 => Some(1u8), _ => None::<u8> }), 1u8, E::A(D(3)));
    show!("f4"); let _ = f4(Some(2u8), risk(6u8), E::B(1, false));
    show!("f4"); let _ = f4(({ Some(1u8) }), pick(true, 5u8, 8u8), E::B(7, true));
    show!("f4"); let _ = f4((match Some("") { Some(v24) => Some(2u8), None => Some(6u8) }), 7u8, E::A(D(0)));
    show!("f5"); let _ = f5(mk(3u8));
    show!("f5"); let _ = f5((match E::A(D(3)) { E::A(v32) => D(0), E::B(v33, v34) if v34 => D(1), _ => D(3) }));
    show!("f5"); let _ = f5(pick(false, D(6), D(5)));
    show!("f5"); let _ = f5((P { a: D(8), b: 8, c: D(18) }).a);
}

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
fn f0() -> Option<bool> {
    for v1 in 0..4u8 { let v3 = |v2: u8| { let mut v4: (P, D) = ({ app(|_| (P { a: D(3), b: 3, c: D(13) }, D(8)), 2u8) }); let mut v18: Vec<i32> = (match (if ((2usize) < (2usize)) { let _ = (match E::A(D(2)) { E::A(v5) => ({ P { a: D(2), b: 2, c: D(12) } }), E::B(v6, v7) if v7 => (if false { show!(((app(|_| v2, 3u8)) as i32)); let v8: u8 = v1; P { a: D(4), b: 4, c: D(14) } } else { P { a: D(0), b: 0, c: D(10) } }), _ => (if true { P { a: D(7), b: 7, c: D(17) } } else { let _ = (if (((3usize + 4usize) % 60) < ((1u8) as usize)) { (match ({ let v10: Vec<u8> = ({ let mut v9: Vec<u8> = Vec::new(); v9.push(1u8); v9 }); let v12 = |v11: u8| { let v13: Vec<P> = Vec::<P>::new(); D(6) }; let _ = v12(8u8); let _ = v12(2); E::A(D(6)) }) { E::A(v14) => D(2), E::B(v15, v16) if v16 => D(6), _ => D(5) }) } else { D(4) }); P { a: D(1), b: 1, c: D(11) } }) }).c; show!(6u8); Some(D(2)) } else { let _ = D(3); Some(D(8)) }) { Some(v17) => Vec::<i32>::new(), None => Vec::<i32>::new() }); E::A(D(0)) }; let _ = v3(5u8); let _ = v3(7);
    for v19 in 0..3u8 { let v20: Option<E> = Some(E::C); } }
    Some(true)
}
fn f1(a0: D, a1: E, a2: u8) -> Option<P> {
    let mut v21: i32 = (6 * 1 % 20);
    let v25: (P, Option<&'static str>) = (if ((false && true) && (5 < v21)) { let mut v24: Vec<Vec<E>> = ({ let mut v22: Vec<Vec<E>> = Vec::new(); v22.push(({ let mut v23: Vec<E> = Vec::new(); v23.push(a1); v23 })); v22 }); (P { a: D(0), b: 0, c: D(10) }, None::<&'static str>) } else { (P { a: D(4), b: 4, c: D(14) }, Some("x")) });
    Some(P { a: D(1), b: 1, c: D(11) })
}
fn f2(a0: Option<D>, a1: D, a2: D) -> D {
    mk(risk(6u8))
}
fn f3(a0: u8, a1: u8) -> Option<bool> {
    let _ = Some(({ if let Some(v27) = (Some(Some(None::<D>)))? { show!("x"); } let mut v28: (bool, i32) = (true, 2); E::C }));
    None::<bool>
}
fn f4(a0: Vec<i32>) -> D {
    D(pick(true, 4u8, 8u8))
}
fn f5() -> (&'static str, usize) {
    ("yy", 3usize)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(D(4u8), E::A(D(0)), 0u8);
    show!("f1"); let _ = f1(D(3u8), E::A(D(3)), 5u8);
    show!("f1"); let _ = f1(({ D(4) }), E::C, 0u8);
    show!("f1"); let _ = f1(pick(true, D(8), D(1)), E::A(D(6)), 7u8);
    show!("f2"); let _ = f2((match Some("yy") { Some(v26) => Some(D(4)), None => None::<D> }), D(0), D(3));
    show!("f2"); let _ = f2(Some(D(5)), mk(2u8), D(4));
    show!("f2"); let _ = f2(Some(D(6)), once(|| D(5)), D(2));
    show!("f2"); let _ = f2(pick(true, None::<D>, Some(D(8))), D(3), D(1));
    show!("f3"); let _ = f3(((7u8) * 7u8 % 20), 2u8);
    show!("f3"); let _ = f3(((5u8) * 3u8 % 20), (P { a: D(7), b: 7, c: D(17) }).b);
    show!("f3"); let _ = f3((if false { 0u8 } else { 1u8 }), 8u8);
    show!("f3"); let _ = f3((if true { 4u8 } else { 5u8 }), 1u8);
    show!("f4"); let _ = f4(Vec::<i32>::new());
    show!("f4"); let _ = f4(pick(false, Vec::<i32>::new(), Vec::<i32>::new()));
    show!("f4"); let _ = f4(Vec::<i32>::new());
    show!("f4"); let _ = f4(Vec::<i32>::new());
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

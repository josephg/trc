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
fn f0(a0: u8, a1: (u8, P), a2: D) -> (E, usize) {
    let v1: u8 = a0;
    (E::B(v1, true), 5usize)
}
fn f1(a0: u8, a1: i32, a2: (D, bool)) -> E {
    let v5: D = mk(a0);
    let mut v6: D = mk(p(a0));
    E::A(mk(0u8))
}
fn f2(a0: (u8, i32), a1: i32, a2: D) -> bool {
    ({ (true && true) })
}
fn f3(a0: P, a1: Option<i32>) -> (D, i32) {
    (a0.a, ((1 + 3) % 60))
}
fn f4(a0: (u8, D), a1: P, a2: D) -> u8 {
    let mut v18: ((u8, D), Option<usize>) = ((6u8, a2), pick(((1usize) < (8usize)), (match E::B(1, false) { E::A(v15) => None::<usize>, E::B(v16, v17) if v17 => Some(3usize), _ => Some(7usize) }), Some(1usize)));
    let _ = pick(((6usize) < (6usize)), Vec::<u8>::new(), Vec::<u8>::new());
    6u8
}
fn f5(a0: E, a1: Vec<i32>) -> (E, D) {
    (a0, (P { a: D(4), b: 4, c: D(14) }).c)
}
fn main() {
    show!("f0"); let _ = f0(once(|| 7u8), ({ (7u8, P { a: D(1), b: 1, c: D(11) }) }), D(0));
    show!("f0"); let _ = f0(p(4u8), (3u8, P { a: D(8), b: 8, c: D(18) }), D(3));
    show!("f0"); let _ = f0((P { a: D(6), b: 6, c: D(16) }).b, (match E::A(D(0)) { E::A(v2) => (6u8, P { a: D(4), b: 4, c: D(14) }), E::B(v3, v4) if v4 => (2u8, P { a: D(3), b: 3, c: D(13) }), _ => (1u8, P { a: D(0), b: 0, c: D(10) }) }), D(6));
    show!("f0"); let _ = f0(((7u8) * 2u8 % 20), (8u8, P { a: D(2), b: 2, c: D(12) }), D(1));
    show!("f1"); let _ = f1((if true { for v7 in 0..2u8 { show!(7u8);
if false { continue }     let _ = D(1); } 1u8 } else { let _ = Vec::<u8>::new(); 0u8 }), 0, (D(4), false));
    show!("f1"); let _ = f1((6 as u8), 8, (D(7), false));
    show!("f1"); let _ = f1(((6u8 + 2u8) % 60), 7, (D(3), true));
    show!("f1"); let _ = f1(pick(true, 7u8, 8u8), 6, (D(2), false));
    show!("f2"); let _ = f2(({ show!("x"); let _ = Vec::<E>::new(); (6u8, 5) }), 0, D(3));
    show!("f2"); let _ = f2((match E::A(D(3)) { E::A(v8) => (7u8, 0), E::B(v9, v10) if v10 => (4u8, 4), _ => (2u8, 3) }), 3, D(7));
    show!("f2"); let _ = f2((7u8, 7), 5, D(2));
    show!("f2"); let _ = f2((2u8, 3), (if true { 4 } else { let v11: E = E::A(D(0)); 2 }), D(7));
    show!("f3"); let _ = f3((match E::A(D(3)) { E::A(v12) => P { a: D(6), b: 6, c: D(16) }, E::B(v13, v14) if v14 => P { a: D(5), b: 5, c: D(15) }, _ => P { a: D(5), b: 5, c: D(15) } }), Some(1));
    show!("f3"); let _ = f3(P { c: D(4), b: 6u8, a: D(1) }, None::<i32>);
    show!("f3"); let _ = f3(P { c: D(4), b: 0u8, a: D(8) }, None::<i32>);
    show!("f3"); let _ = f3(P { c: D(7), b: 5u8, a: D(1) }, Some(0));
    show!("f4"); let _ = f4(({ (3u8, D(3)) }), (match E::C { E::A(v19) => P { a: D(5), b: 5, c: D(15) }, E::B(v20, v21) if v21 => P { a: D(5), b: 5, c: D(15) }, _ => P { a: D(0), b: 0, c: D(10) } }), D(5));
    show!("f4"); let _ = f4(once(|| (7u8, D(1))), P { c: D(6), b: 0u8, a: D(8) }, D(7));
    show!("f4"); let _ = f4((3u8, D(8)), P { a: D(6), b: 6, c: D(16) }, D(1));
    show!("f4"); let _ = f4((2u8, D(4)), P { c: D(5), b: 5u8, a: D(5) }, D(6));
    show!("f5"); let _ = f5(E::B(1, false), (match E::A(D(0)) { E::A(v22) => Vec::<i32>::new(), E::B(v23, v24) if v24 => Vec::<i32>::new(), _ => Vec::<i32>::new() }));
    show!("f5"); let _ = f5(E::A(D(4)), ({ let mut v25: Vec<i32> = Vec::new(); v25.push(5); v25 }));
    show!("f5"); let _ = f5(once(|| E::A(D(3))), ({ let mut v26: Vec<i32> = Vec::new(); v26.push(1); v26 }));
    show!("f5"); let _ = f5(E::B(1u8, false), Vec::<i32>::new());
}

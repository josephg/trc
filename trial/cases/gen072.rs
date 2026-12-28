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
fn f0(a0: Vec<u8>, a1: E, a2: i32) -> D {
    D((if true { 6u8 } else { for v1 in 0..3u8 { let _ = D(5);
    for v2 in 0..4u8 {  } } 8u8 }))
}
fn f1(a0: D) -> (D, D) {
    let v9: D = app(|_| (if (2 == 4) { D(3u8) } else { let _ = Vec::<D>::new(); D(2) }), 0u8);
    (D(3), D(0))
}
fn f2() -> Option<bool> {
    (match Some(6u8) { Some(v14) => None::<u8>, None => Some(6u8) }).map(|v13| true)
}
fn f3(a0: u8, a1: (u8, D), a2: D) -> (u8, usize) {
    let v17: (usize, i32) = ((if (a0 < (7u8)) { 6usize } else { let v16: i32 = ((((((3 + 1) % 60) + ((2u8) as i32)) % 60) + ((match Some(Vec::<D>::new()) { Some(v15) => 1u8, None => 8u8 }) as i32)) % 60); app(|_| 7usize, 0u8) }), 2);
    (5u8, 6usize)
}
fn f4(a0: D) -> E {
    let mut v29: u8 = (if (match E::B(7u8, true) { E::A(v18) => true, E::B(v19, v20) if v20 => false, _ => true }) { if true { for v21 in 0..4u8 { let mut v22: D = D(4);
if true { break }     let v24 = |v23: u8| { true }; let _ = v24(5u8); let _ = v24(1); }
    for v25 in 0..2u8 { if true { let mut v26: Option<i32> = None::<i32>;
    let mut v27: E = E::C; }
    show!(v25); } } else { let _ = P { a: D(1), b: 1, c: D(11) }; } let v28: (D, Vec<E>) = (D(5), Vec::<E>::new()); 0u8 } else { 2u8 });
    E::B(4, false)
}
fn f5() -> E {
    if let Some(v36) = Some((P { a: D(7), b: 7, c: D(17) }).b) { let mut v37: i32 = (((v36 + v36) % 60) as i32); }
    once(|| E::C)
}
fn main() {
    show!("f0"); let _ = f0((match E::B(1, false) { E::A(v3) => Vec::<u8>::new(), E::B(v4, v5) if v5 => Vec::<u8>::new(), _ => Vec::<u8>::new() }), E::B(4, false), 4);
    show!("f0"); let _ = f0(({ let mut v6: Vec<u8> = Vec::new(); v6.push(1u8); v6 }), once(|| E::B(1, false)), 5);
    show!("f0"); let _ = f0(({ let mut v7: Vec<u8> = Vec::new(); v7.push(2u8); v7 }), E::A(D(1)), 3);
    show!("f0"); let _ = f0(({ let mut v8: Vec<u8> = Vec::new(); v8.push(7u8); v8 }), E::B(8u8, true), 8);
    show!("f1"); let _ = f1(mk(1u8));
    show!("f1"); let _ = f1(pick(false, D(5), D(4)));
    show!("f1"); let _ = f1((if true { D(6) } else { for v10 in 0..2u8 { let v11: Option<i32> = None::<i32>;
    let mut v12: &'static str = "yy"; } D(4) }));
    show!("f1"); let _ = f1(f0(Vec::<u8>::new(), E::A(D(3)), 7));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(((3u8 + 8u8) % 60), (2u8, D(4)), D(6));
    show!("f3"); let _ = f3(once(|| 8u8), (1u8, D(0)), D(3));
    show!("f3"); let _ = f3(((4usize) as u8), (7u8, D(1)), D(0));
    show!("f3"); let _ = f3((P { a: D(2), b: 2, c: D(12) }).b, (3u8, D(3)), D(3));
    show!("f4"); let _ = f4((match E::A(D(6)) { E::A(v30) => D(5), E::B(v31, v32) if v32 => D(5), _ => D(2) }));
    show!("f4"); let _ = f4((match E::C { E::A(v33) => D(7), E::B(v34, v35) if v35 => D(1), _ => D(8) }));
    show!("f4"); let _ = f4(mk(6u8));
    show!("f4"); let _ = f4(pick(true, D(8), D(4)));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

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
fn f0(a0: i32, a1: usize, a2: D) -> Option<P> {
    if ((pick(false, 4u8, 0u8)) < ((P { a: D(4), b: 4, c: D(14) }).b)) { let mut v1: &'static str = p("x");
    v1 = v1; }
    None::<P>
}
fn f1(a0: (u8, i32)) -> Option<P> {
    app(|_| (if false { let _ = P { a: D(3), b: 3, c: D(13) }; Some(P { a: D(3), b: 3, c: D(13) }) } else { None::<P> }), 4u8)
}
fn f2(a0: (usize, i32)) -> i32 {
    ((once(|| 5) + 5) % 60)
}
fn f3(a0: Vec<usize>) -> Vec<D> {
    ({ let mut v13: Vec<D> = Vec::new(); v13.push(D(7u8)); v13 })
}
fn f4(a0: Option<u8>, a1: &'static str) -> usize {
    show!((match (if (false && false) { let mut v17: D = D(2); let mut v18: u8 = 1u8; E::A(D(0)) } else { E::A(D(0)) }) { E::A(v19) => 7u8, E::B(v20, v21) if v21 => v20, _ => 8u8 }));
    8usize
}
fn f5(a0: Option<usize>) -> i32 {
    (if true { let _ = D(5); 6 } else { 5 })
}
fn main() {
    show!("f0"); let _ = f0((if true { let v3 = |v2: u8| { Some(0usize) }; let _ = v3(3u8); let _ = v3(6); 3 } else { 6 }), 0usize, D(7));
    show!("f0"); let _ = f0((if true { let _ = Some(4u8); 8 } else { for v4 in 0..4u8 { for v5 in 0..4u8 { show!(7usize);
    let v6: u8 = v5; }
if false { continue }     let _ = None::<i32>; } let mut v7: u8 = 2u8; 6 }), 6usize, D(1));
    show!("f0"); let _ = f0(pick(false, 8, 6), 4usize, D(0));
    show!("f0"); let _ = f0((if false { 7 } else { show!(4u8); for v8 in 0..4u8 { let _ = ("", 1usize); } 1 }), 5usize, D(6));
    show!("f1"); let _ = f1((7u8, 0));
    show!("f1"); let _ = f1(({ (3u8, 8) }));
    show!("f1"); let _ = f1((match Some(3) { Some(v9) => (8u8, 0), None => (2u8, 5) }));
    show!("f1"); let _ = f1((match None::<Option<D>> { Some(v10) => (8u8, 4), None => (5u8, 4) }));
    show!("f2"); let _ = f2((if false { let mut v11: u8 = 0u8; (5usize, 2) } else { let _ = Vec::<D>::new(); (3usize, 5) }));
    show!("f2"); let _ = f2((match Some(Some(D(6))) { Some(v12) => (4usize, 0), None => (0usize, 6) }));
    show!("f2"); let _ = f2((6usize, 4));
    show!("f2"); let _ = f2((2usize, 3));
    show!("f3"); let _ = f3(pick(true, Vec::<usize>::new(), Vec::<usize>::new()));
    show!("f3"); let _ = f3(({ let mut v14: Vec<usize> = Vec::new(); v14.push(2usize); v14 }));
    show!("f3"); let _ = f3(({ let mut v15: Vec<usize> = Vec::new(); v15.push(1usize); v15 }));
    show!("f3"); let _ = f3(({ let mut v16: Vec<usize> = Vec::new(); v16.push(5usize); v16 }));
    show!("f4"); let _ = f4((Some(8u8)).map(|v22| v22), "x");
    show!("f4"); let _ = f4(pick(true, None::<u8>, None::<u8>), "");
    show!("f4"); let _ = f4(Some(3u8), p("yy"));
    show!("f4"); let _ = f4((None::<u8>).map(|v23| 6u8), "");
    show!("f5"); let _ = f5((match E::A(D(6)) { E::A(v24) => None::<usize>, E::B(v25, v26) if v26 => Some(6usize), _ => Some(0usize) }));
    show!("f5"); let _ = f5(pick(false, Some(7usize), Some(6usize)));
    show!("f5"); let _ = f5((if true { Some(6usize) } else { let mut v27: P = P { a: D(2), b: 2, c: D(12) }; let _ = (5, 3usize); Some(6usize) }));
    show!("f5"); let _ = f5((match Some(7) { Some(v28) => Some(2usize), None => None::<usize> }));
}

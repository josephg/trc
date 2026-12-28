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
fn f0() -> &'static str {
    (if (false && true) { "yy" } else { if let Some(v1) = Some(Vec::<i32>::new()) { let mut v2: &'static str = "yy";
    let v4 = |v3: u8| { 2usize }; let _ = v4(3u8); let _ = v4(5); } let mut v5: u8 = 0u8; "" })
}
fn f1(a0: Vec<u8>, a1: Vec<E>, a2: D) -> usize {
    if (match Some(D(2)) { Some(v6) => true, None => true }) { return (if false { if let Some(v7) = Some((8, "x")) { if let Some(v8) = Some(1) { show!(v8);
    let v9: i32 = v8; }
    let _ = P { a: D(2), b: 2, c: D(12) }; } 1usize } else { show!(5u8); 7usize }); }
    4usize
}
fn f2(a0: D) -> usize {
    (match E::A(D(5)) { E::A(v14) => ({ let _ = Vec::<i32>::new(); let v18 = |v17: u8| { let mut v19: u8 = 7u8; D(4) }; let _ = v18(3u8); let _ = v18(6); 7usize }), E::B(v15, v16) if v16 => 7usize, _ => 4usize })
}
fn f3() -> Option<P> {
    let _ = ({ let _ = (match Some((match None::<Option<i32>> { Some(v21) => (P { a: D(8), b: 8, c: D(18) }, 7u8), None => (P { a: D(5), b: 5, c: D(15) }, 7u8) })) { Some(v22) => Some(""), None => None::<&'static str> }); P { a: D(8), b: 8, c: D(18) } });
    Some(P { a: D(1), b: 1, c: D(11) })
}
fn f4(a0: i32, a1: u8, a2: u8) -> &'static str {
    once(|| ({ "yy" }))
}
fn f5(a0: Vec<usize>) -> Option<D> {
    for v26 in 0..4u8 { let _ = pick(once(|| true), (6u8, E::B(4, false)), (0u8, E::C));
    let _ = P { a: D(0), b: 0, c: D(10) }; }
    None::<D>
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(({ let mut v10: Vec<u8> = Vec::new(); v10.push(6u8); v10 }), ({ Vec::<E>::new() }), D(0));
    show!("f1"); let _ = f1(({ let mut v11: Vec<u8> = Vec::new(); v11.push(3u8); v11 }), Vec::<E>::new(), D(0));
    show!("f1"); let _ = f1(({ let mut v12: Vec<u8> = Vec::new(); v12.push(6u8); v12 }), ({ let mut v13: Vec<E> = Vec::new(); v13.push(E::A(D(0))); v13 }), D(0));
    show!("f1"); let _ = f1(pick(false, Vec::<u8>::new(), Vec::<u8>::new()), Vec::<E>::new(), D(6));
    show!("f2"); let _ = f2(D(6u8));
    show!("f2"); let _ = f2(D(3));
    show!("f2"); let _ = f2(({ D(5) }));
    show!("f2"); let _ = f2((match Some(true) { Some(v20) => D(2), None => D(5) }));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(once(|| 6), 4u8, 8u8);
    show!("f4"); let _ = f4(5, (match E::A(D(0)) { E::A(v23) => 3u8, E::B(v24, v25) if v25 => 3u8, _ => 5u8 }), 8u8);
    show!("f4"); let _ = f4((if false { 7 } else { 1 }), 0u8, 6u8);
    show!("f4"); let _ = f4(1, (Some(D(8))).more(), 5u8);
    show!("f5"); let _ = f5(once(|| Vec::<usize>::new()));
    show!("f5"); let _ = f5(({ let mut v27: Vec<usize> = Vec::new(); v27.push(3usize); v27 }));
    show!("f5"); let _ = f5(Vec::<usize>::new());
    show!("f5"); let _ = f5((if true { let _ = P { a: D(0), b: 0, c: D(10) }; Vec::<usize>::new() } else { Vec::<usize>::new() }));
}

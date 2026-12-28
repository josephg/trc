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
fn f0(a0: u8, a1: u8, a2: P) -> Vec<P> {
    (match E::A(D(3)) { E::A(v1) => Vec::<P>::new(), E::B(v2, v3) if v3 => Vec::<P>::new(), _ => Vec::<P>::new() })
}
fn f1() -> (usize, E) {
    let _ = once(|| mk(6u8));
    (7usize, E::C)
}
fn f2(a0: bool) -> i32 {
    let _ = ({ let mut v9: Vec<E> = Vec::new(); v9.push(app(|_| E::B(5u8, false), 6u8)); v9 });
    let mut v13: D = (match (match ({ for v10 in 0..3u8 { if once(|| a0) { let _ = (((2u8) as i32), v10); }
    let _ = Vec::<i32>::new(); } Some(Some(0u8)) }) { Some(v11) => Some(5), None => Some(3) }) { Some(v12) => D(3), None => D(3) });
    0
}
fn f3() -> D {
    if let Some(v15) = Some(pick(false, Some(3usize), None::<usize>)) {  }
    D(8)
}
fn f4(a0: D) -> u8 {
    for v16 in 0..3u8 { if let Some(v17) = Some(D(0)) { let mut v22: usize = (match Some(D(3)) { Some(v18) => 8usize, None => (if false { show!(v16); 6usize } else { let v20 = |v19: u8| { show!(0usize); let mut v21: u8 = 1u8; D(3) }; let _ = v20(1u8); let _ = v20(4); 7usize }) });
    let mut v23: E = E::C; }
if false { continue }     let v24: D = D(8); }
    2u8
}
fn f5(a0: &'static str, a1: u8) -> i32 {
    f2((match E::B(7, true) { E::A(v25) => true, E::B(v26, v27) if v27 => true, _ => false }))
}
fn main() {
    show!("f0"); let _ = f0((if true { let _ = E::C; let _ = (E::C, 6u8); 6u8 } else { let _ = Vec::<D>::new(); show!(5usize); 6u8 }), 0u8, P { a: D(5), b: 5, c: D(15) });
    show!("f0"); let _ = f0((if true { 3u8 } else { if false { let v4: P = P { a: D(3), b: 3, c: D(13) };
    show!(false); } else { let v5: D = D(1); } let _ = P { a: D(4), b: 4, c: D(14) }; 8u8 }), 1u8, P { a: D(5), b: 5, c: D(15) });
    show!("f0"); let _ = f0((D(0)).eat(), pick(false, 8u8, 2u8), P { a: D(7), b: 7, c: D(17) });
    show!("f0"); let _ = f0((P { a: D(0), b: 0, c: D(10) }).b, (match E::C { E::A(v6) => 4u8, E::B(v7, v8) if v8 => v7, _ => 3u8 }), P { a: D(1), b: 1, c: D(11) });
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(((6u8) < (2u8)));
    show!("f2"); let _ = f2((match Some(None::<u8>) { Some(v14) => false, None => true }));
    show!("f2"); let _ = f2((true && false));
    show!("f2"); let _ = f2((true || true));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(pick(true, D(0), D(0)));
    show!("f4"); let _ = f4(({ D(7) }));
    show!("f4"); let _ = f4(once(|| D(8)));
    show!("f4"); let _ = f4(once(|| D(3)));
    show!("f5"); let _ = f5("", risk(8u8));
    show!("f5"); let _ = f5((match E::C { E::A(v28) => "", E::B(v29, v30) if v30 => "x", _ => "x" }), 6u8);
    show!("f5"); let _ = f5(p(""), p(3u8));
    show!("f5"); let _ = f5(p("yy"), p(7u8));
}

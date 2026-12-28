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
fn f0(a0: u8, a1: u8) -> u8 {
    app(|_| 3u8, 3u8)
}
fn f1() -> Vec<P> {
    ({ let mut v5: Vec<P> = Vec::new(); v5.push((match None::<(P, u8)> { Some(v6) => P { a: D(5), b: 5, c: D(15) }, None => P { a: D(1), b: 1, c: D(11) } })); v5 })
}
fn f2(a0: E) -> u8 {
    once(|| (P { a: D(4), b: 4, c: D(14) }).b)
}
fn f3(a0: Option<usize>) -> u8 {
    let _ = (if app(|_| (match None::<Option<u8>> { Some(v8) => true, None => true }), 8u8) { ({ let mut v9: Vec<P> = Vec::new(); v9.push(P { c: D(8), b: 6u8, a: D(1) }); v9 }) } else { let v11 = |v10: u8| { let mut v12: usize = 2usize; once(|| v10) }; let _ = v11(0u8); let _ = v11(7); let v13: u8 = 7u8; Vec::<P>::new() });
    4u8
}
fn f4() -> &'static str {
    (if false { let _ = (8u8, 0usize); let mut v16: i32 = 6; "yy" } else { "yy" })
}
fn f5(a0: P, a1: P) -> usize {
    show!(f4());
    if ({ let v31: E = (match once(|| (if true { let mut v27: E = E::B((if app(|_| false, 0u8) { show!((match Some(E::B(7, true)) { Some(v17) => (((Some(D(5))).more()) as i32), None => (({ for v18 in 0..4u8 { show!(((((match E::B(4, false) { E::A(v19) => 1usize, E::B(v20, v21) if v21 => 8usize, _ => 1usize }) + 3usize) % 60) as i32));
    let mut v24: Option<(i32, i32)> = (Some(((6u8) * 8u8 % 20))).map(|v22| (match Some(Some(D(1))) { Some(v23) => (6, 6), None => (0, 4) })); } 5u8 }) as i32) })); let v25: Vec<P> = Vec::<P>::new(); 4u8 } else { show!(7usize); let mut v26: (E, D) = (E::C, D(4)); 4u8 }), true); Some(E::A(D(0))) } else { if false { let v28: E = E::B(7, true);
    let _ = D(4); } let v29: D = D(8); Some(E::A(D(6))) })) { Some(v30) => E::C, None => E::B(7, true) }); true }) { return 8usize; }
    1usize
}
fn main() {
    show!("f0"); let _ = f0((match Some((false, 4u8)) { Some(v1) => 6u8, None => 7u8 }), 2u8);
    show!("f0"); let _ = f0((match E::C { E::A(v2) => 6u8, E::B(v3, v4) if v4 => v3, _ => 0u8 }), 2u8);
    show!("f0"); let _ = f0(({ 0u8 }), (P { a: D(6), b: 6, c: D(16) }).b);
    show!("f0"); let _ = f0(((3u8 + 3u8) % 60), 0u8);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2((if true { let mut v7: Option<E> = Some(E::B(4, false)); show!(false); E::B(1, false) } else { let _ = D(0); let _ = (true, true); E::B(4, false) }));
    show!("f2"); let _ = f2(E::B(0u8, true));
    show!("f2"); let _ = f2(E::B(3u8, true));
    show!("f2"); let _ = f2(E::B(1, false));
    show!("f3"); let _ = f3((match None::<Vec<usize>> { Some(v14) => Some(3usize), None => Some(3usize) }));
    show!("f3"); let _ = f3((Some(0u8)).map(|v15| 8usize));
    show!("f3"); let _ = f3(({ Some(0usize) }));
    show!("f3"); let _ = f3(pick(true, Some(6usize), Some(3usize)));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(pick(true, P { a: D(7), b: 7, c: D(17) }, P { a: D(7), b: 7, c: D(17) }), P { a: D(1), b: 1, c: D(11) });
    show!("f5"); let _ = f5(P { a: D(0), b: 0, c: D(10) }, P { a: D(4), b: 4, c: D(14) });
    show!("f5"); let _ = f5(P { c: D(7), b: 3u8, a: D(3) }, P { a: D(0), b: 0, c: D(10) });
    show!("f5"); let _ = f5((if false { P { a: D(0), b: 0, c: D(10) } } else { P { a: D(1), b: 1, c: D(11) } }), P { a: D(5), b: 5, c: D(15) });
}

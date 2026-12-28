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
fn f0() -> Option<E> {
    for v1 in 0..4u8 { let v2: P = P { a: D(8), b: 8, c: D(18) }; }
    None::<E>
}
fn f1(a0: Option<D>, a1: D, a2: Vec<P>) -> Vec<usize> {
    ({ Vec::<usize>::new() })
}
fn f2(a0: (D, D), a1: i32, a2: bool) -> Option<P> {
    show!((if true { show!(p(a1)); Some(false) } else { None::<bool> })?);
    show!((if a2 { (D(8u8)).eat() } else { let mut v4: (u8, D) = (Some((6u8, D(4))))?; risk((if a2 { let _ = P { c: (if a2 { if a2 { return pick(false, Some(P { a: D(3), b: 3, c: D(13) }), None::<P>); } show!(8u8); D(0) } else { let v5: E = E::B(7, true); D(5) }), b: 8u8, a: D(6) }; let v6: Option<&'static str> = Some("x"); 0u8 } else { let mut v7: u8 = 0u8; 2u8 })) }));
    Some(P { a: D(1), b: 1, c: D(11) })
}
fn f3(a0: u8, a1: P, a2: D) -> Vec<D> {
    let mut v12: Option<D> = Some(D(a0));
    ({ let mut v13: Vec<D> = Vec::new(); v13.push(a2); v13 })
}
fn f4() -> i32 {
    if (match Some(E::B(1, false)) { Some(v14) => (false && true), None => app(|_| false, 6u8) }) {  }
    6
}
fn f5(a0: D, a1: D) -> E {
    if once(|| (match Some(Some(P { a: D(1), b: 1, c: D(11) })) { Some(v15) => false, None => true })) { let _ = D(3);
    let mut v16: i32 = 8; }
    E::B(1, false)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(Some(D(1)), mk(7u8), Vec::<P>::new());
    show!("f1"); let _ = f1(None::<D>, mk(5u8), Vec::<P>::new());
    show!("f1"); let _ = f1(Some(D(8)), (match Some((false, D(5))) { Some(v3) => D(5), None => D(0) }), Vec::<P>::new());
    show!("f1"); let _ = f1(Some(D(8)), ({ D(5) }), Vec::<P>::new());
    show!("f2"); let _ = f2((D(3), D(8)), 1, true);
    show!("f2"); let _ = f2((D(5), D(7)), 1, false);
    show!("f2"); let _ = f2((D(1), D(7)), 3, true);
    show!("f2"); let _ = f2((if false { show!(2u8); let v9 = |v8: u8| { D(7) }; let _ = v9(5u8); let _ = v9(4); (D(8), D(0)) } else { let v10: Vec<Option<i32>> = Vec::<Option<i32>>::new(); let v11: D = D(4); (D(0), D(6)) }), 7, false);
    show!("f3"); let _ = f3(size(D(3)), P { c: D(6), b: 0u8, a: D(5) }, D(0));
    show!("f3"); let _ = f3((0 as u8), ({ P { a: D(5), b: 5, c: D(15) } }), D(2));
    show!("f3"); let _ = f3(risk(2u8), P { c: D(1), b: 3u8, a: D(2) }, D(8));
    show!("f3"); let _ = f3(((2u8 + 8u8) % 60), P { a: D(7), b: 7, c: D(17) }, D(7));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(({ let v17: Option<P> = Some(P { a: D(7), b: 7, c: D(17) }); let _ = E::C; D(3) }), D(1));
    show!("f5"); let _ = f5((match None::<D> { Some(v18) => D(2), None => D(4) }), D(7));
    show!("f5"); let _ = f5(mk(3u8), D(2u8));
    show!("f5"); let _ = f5(({ let mut v19: D = D(6); D(3) }), D(2));
}

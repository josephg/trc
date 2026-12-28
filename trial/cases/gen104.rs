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
fn f0(a0: i32, a1: Vec<E>) -> u8 {
    ((p(6u8) + 0u8) % 60)
}
fn f1() -> bool {
    ((false && false) || false)
}
fn f2(a0: bool, a1: usize) -> Vec<u8> {
    let v8 = |v7: u8| { let v9: (Option<i32>, Option<P>) = (Some(1), Some(P { a: D(8), b: 8, c: D(18) })); show!(a1); (D(7), 8u8) }; let _ = v8(2u8); let _ = v8(2);
    Vec::<u8>::new()
}
fn f3(a0: (D, i32), a1: usize) -> u8 {
    if let Some(v19) = ((None::<u8>).map(|v18| 3u8)).map(|v17| "yy") { let mut v20: (E, Vec<u8>) = (E::C, Vec::<u8>::new()); }
    1u8
}
fn f4(a0: i32) -> Option<u8> {
    if f1() { return Some(1u8); }
    pick(true, Some(6u8), Some(6u8))
}
fn f5() -> P {
    show!(({ let mut v22: P = pick((match None::<Vec<P>> { Some(v21) => false, None => false }), P { a: D(4), b: 4, c: D(14) }, P { a: D(5), b: 5, c: D(15) }); P { a: D(5), b: 5, c: D(15) } }).b);
    P { a: D(7), b: 7, c: D(17) }
}
fn main() {
    show!("f0"); let _ = f0(({ 2 }), (match E::C { E::A(v1) => Vec::<E>::new(), E::B(v2, v3) if v3 => Vec::<E>::new(), _ => Vec::<E>::new() }));
    show!("f0"); let _ = f0(((7u8) as i32), ({ let mut v4: Vec<E> = Vec::new(); v4.push(E::A(D(3))); v4 }));
    show!("f0"); let _ = f0(((4u8) as i32), ({ let mut v5: Vec<E> = Vec::new(); v5.push(E::C); v5 }));
    show!("f0"); let _ = f0((if true { let mut v6: i32 = 8; 2 } else { let _ = D(5); 8 }), Vec::<E>::new());
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(!false, (match E::C { E::A(v10) => 2usize, E::B(v11, v12) if v12 => 6usize, _ => 5usize }));
    show!("f2"); let _ = f2(pick(false, true, false), 5usize);
    show!("f2"); let _ = f2(true, (match None::<E> { Some(v13) => 2usize, None => 8usize }));
    show!("f2"); let _ = f2((if true { let mut v14: Option<bool> = None::<bool>; let v15: (usize, bool) = (0usize, true); true } else { let mut v16: D = D(2); true }), 6usize);
    show!("f3"); let _ = f3((D(0), 2), once(|| 4usize));
    show!("f3"); let _ = f3((D(7), 8), 5usize);
    show!("f3"); let _ = f3((D(7), 8), 3usize);
    show!("f3"); let _ = f3(once(|| (D(4), 3)), 2usize);
    show!("f4"); let _ = f4(((1usize) as i32));
    show!("f4"); let _ = f4(0);
    show!("f4"); let _ = f4(pick(true, 2, 7));
    show!("f4"); let _ = f4((4 * 5 % 20));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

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
fn f0(a0: E, a1: D, a2: u8) -> Option<u8> {
    if ((match Some(D(2)) { Some(v1) => 1, None => 8 }) == (if false { let v2: u8 = 8u8; if false { let mut v3: u8 = a2;
    let mut v4: D = D(6); } else { let _ = P { a: D(2), b: 2, c: D(12) }; } 7 } else { let v5: D = D(3); 2 })) { let mut v6: Vec<Vec<P>> = Vec::<Vec<P>>::new();
    let mut v7: D = D(3); } else { if true { return Some(1u8); } }
    None::<u8>
}
fn f1() -> bool {
    let _ = (match Some(1) { Some(v10) => Vec::<u8>::new(), None => Vec::<u8>::new() });
    false
}
fn f2() -> bool {
    if (true || true) { return pick(true, false, true); }
    let v11: Vec<P> = ({ pick(true, Vec::<P>::new(), Vec::<P>::new()) });
    f1()
}
fn f3(a0: E, a1: i32, a2: P) -> u8 {
    ({ let mut v12: Option<usize> = Some(6usize); let _ = None::<usize>; 7u8 })
}
fn f4(a0: bool, a1: Option<i32>) -> u8 {
    p(app(|_| 3u8, 7u8))
}
fn f5(a0: D, a1: D, a2: (bool, usize)) -> Option<bool> {
    show!(6u8);
    ({ Some(Some(false)) })?
}
fn main() {
    show!("f0"); let _ = f0(once(|| E::B(4, false)), mk(2u8), 5u8);
    show!("f0"); let _ = f0((match Some(None::<bool>) { Some(v8) => E::B(1, false), None => E::A(D(6)) }), D(4), 5u8);
    show!("f0"); let _ = f0(({ E::A(D(6)) }), (match None::<u8> { Some(v9) => D(5), None => D(7) }), 2u8);
    show!("f0"); let _ = f0(app(|_| E::B(7, true), 8u8), mk(1u8), 5u8);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(E::A(D(3)), (4 * 4 % 20), P { a: D(8), b: 8, c: D(18) });
    show!("f3"); let _ = f3(({ E::B(4, false) }), 7, P { a: D(7), b: 7, c: D(17) });
    show!("f3"); let _ = f3(E::B(2u8, true), 1, P { a: D(0), b: 0, c: D(10) });
    show!("f3"); let _ = f3(E::C, ((4 + 7) % 60), P { a: D(8), b: 8, c: D(18) });
    show!("f4"); let _ = f4((true || false), Some(5));
    show!("f4"); let _ = f4(f1(), ({ Some(1) }));
    show!("f4"); let _ = f4(once(|| false), once(|| None::<i32>));
    show!("f4"); let _ = f4(((8u8) < (2u8)), None::<i32>);
    show!("f5"); let _ = f5(D(4), pick(false, D(1), D(1)), (true, 8usize));
    show!("f5"); let _ = f5(pick(true, D(6), D(0)), D(5), (false, 7usize));
    show!("f5"); let _ = f5((match Some((1, false)) { Some(v13) => D(1), None => D(1) }), D(7), (true, 0usize));
    show!("f5"); let _ = f5((match E::A(D(0)) { E::A(v14) => D(7), E::B(v15, v16) if v16 => D(5), _ => D(3) }), D(3), (true, 8usize));
}

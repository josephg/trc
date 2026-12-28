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
fn f0() -> Vec<D> {
    if ({ let v2 = |v1: u8| { (8usize, D(1)) }; let _ = v2(1u8); let _ = v2(5); false }) { if true { let mut v3: usize = 6usize;
    for v4 in 0..3u8 { if let Some(v5) = Some(6usize) { let _ = E::C;
    let _ = None::<P>; }
if true { continue } } }
    if true { return Vec::<D>::new(); } }
    Vec::<D>::new()
}
fn f1() -> Option<u8> {
    let mut v13: Vec<P> = ({ let mut v6: Vec<P> = Vec::new(); v6.push((match (match E::A(D(3)) { E::A(v7) => E::A(D(3)), E::B(v8, v9) if v9 => E::B(1, false), _ => E::B(1, false) }) { E::A(v10) => P { a: D(7), b: 7, c: D(17) }, E::B(v11, v12) if v12 => P { a: D(7), b: 7, c: D(17) }, _ => P { a: D(3), b: 3, c: D(13) } })); v6 });
    None::<u8>
}
fn f2() -> D {
    let _ = mk(1u8);
    D(0)
}
fn f3(a0: u8) -> bool {
    app(|_| (3 < 2), 0u8)
}
fn f4() -> Vec<u8> {
    (if ((6usize) < (3usize)) { show!(5u8); show!("yy"); Vec::<u8>::new() } else { let mut v17: Vec<&'static str> = Vec::<&'static str>::new(); let mut v18: (usize, E) = (4usize, E::A(D(3))); Vec::<u8>::new() })
}
fn f5() -> Option<u8> {
    if true { return f1(); }
    let mut v19: D = app(|_| pick(false, mk(2u8), D(3)), 5u8);
    Some(3u8)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(pick(false, 5u8, 7u8));
    show!("f3"); let _ = f3(((7u8 + 6u8) % 60));
    show!("f3"); let _ = f3((match E::C { E::A(v14) => 2u8, E::B(v15, v16) if v16 => 0u8, _ => 1u8 }));
    show!("f3"); let _ = f3(app(|_| 5u8, 0u8));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

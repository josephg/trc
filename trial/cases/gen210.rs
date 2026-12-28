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
    (match ({ let mut v1: Option<Option<D>> = None::<Option<D>>; None::<&'static str> }) { Some(v2) => Vec::<D>::new(), None => Vec::<D>::new() })
}
fn f1() -> Option<usize> {
    let mut v3: u8 = 2u8;
    let v5 = |v4: u8| { let _ = mk(v3); for v6 in 0..4u8 { if (true && true) { continue } } 3 }; let _ = v5(6u8); let _ = v5(3);
    None::<usize>
}
fn f2(a0: (u8, i32)) -> E {
    let v7: u8 = ((2 as usize) as u8);
    let v9: Option<usize> = Some((match None::<E> { Some(v8) => 2usize, None => ((2usize + 2usize) % 60) }));
    E::A(once(|| D(0)))
}
fn f3() -> D {
    (match Some(5usize) { Some(v14) => D(3), None => D(8) })
}
fn f4() -> P {
    let v16: Vec<(u8, i32)> = ({ let mut v15: Vec<(u8, i32)> = Vec::new(); v15.push((6u8, 6)); v15 });
    P { a: D(1), b: 1, c: D(11) }
}
fn f5(a0: E) -> (&'static str, D) {
    (match a0 { E::A(v17) => ("yy", D(2)), E::B(v18, v19) if v19 => ("yy", D(2)), _ => ("x", D(1)) })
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
    show!("f2"); let _ = f2((4u8, 5));
    show!("f2"); let _ = f2(({ if false { let mut v10: D = D(1);
    let v11: Option<u8> = Some(2u8); } (0u8, 0) }));
    show!("f2"); let _ = f2((if true { let mut v12: Option<E> = Some(E::B(4, false)); let mut v13: P = P { a: D(3), b: 3, c: D(13) }; (8u8, 1) } else { let _ = (E::A(D(6)), E::C); show!("yy"); (1u8, 1) }));
    show!("f2"); let _ = f2((6u8, 4));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(pick(true, E::C, E::B(1, false)));
    show!("f5"); let _ = f5(E::A(D(1)));
    show!("f5"); let _ = f5(pick(false, E::A(D(3)), E::A(D(6))));
    show!("f5"); let _ = f5(E::A(D(4)));
}

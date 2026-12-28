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
fn f0(a0: (E, i32)) -> i32 {
    let mut v2: &'static str = app(|_| (match Some(None::<D>) { Some(v1) => pick(true, "", "x"), None => once(|| "") }), 7u8);
    0
}
fn f1() -> i32 {
    (((6 * 4 % 20) + (4 * 1 % 20)) % 60)
}
fn f2(a0: Option<u8>, a1: usize, a2: (bool, u8)) -> Vec<D> {
    ({ show!(true); let v3: Vec<&'static str> = Vec::<&'static str>::new(); Vec::<D>::new() })
}
fn f3(a0: E) -> (&'static str, usize) {
    if let Some(v8) = pick(((8usize) < (7usize)), ({ let v7: Option<D> = Some(mk(((2u8) * 5u8 % 20))); show!(5usize); None::<Vec<&'static str>> }), Some(Vec::<&'static str>::new())) { let v10 = |v9: u8| { let _ = Some(P { a: D(6), b: 6, c: D(16) }); let _ = D(5); Vec::<&'static str>::new() }; let _ = v10(0u8); let _ = v10(6); }
    ("", 0usize)
}
fn f4() -> D {
    let v17: P = pick((match E::B(7, true) { E::A(v14) => true, E::B(v15, v16) if v16 => v16, _ => true }), P { a: D(6), b: 6, c: D(16) }, P { a: D(7), b: 7, c: D(17) });
    D(3)
}
fn f5(a0: i32) -> usize {
    pick((1 < a0), 4usize, 8usize)
}
fn main() {
    show!("f0"); let _ = f0(pick(true, (E::C, 4), (E::C, 0)));
    show!("f0"); let _ = f0((E::C, 2));
    show!("f0"); let _ = f0(({ show!(5u8); (E::C, 0) }));
    show!("f0"); let _ = f0((E::A(D(6)), 4));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(({ let v4: u8 = 7u8; let _ = Vec::<D>::new(); Some(0u8) }), 6usize, (true, 3u8));
    show!("f2"); let _ = f2(Some(7u8), 1usize, (true, 2u8));
    show!("f2"); let _ = f2((if true { let v5: Option<Option<D>> = None::<Option<D>>; Some(0u8) } else { None::<u8> }), 0usize, (false, 2u8));
    show!("f2"); let _ = f2((None::<u8>).map(|v6| 3u8), 8usize, (false, 6u8));
    show!("f3"); let _ = f3(E::B(2u8, true));
    show!("f3"); let _ = f3(({ let _ = (E::A(D(6)), "x"); E::B(4, false) }));
    show!("f3"); let _ = f3(E::A(D(4)));
    show!("f3"); let _ = f3((match E::B(4, false) { E::A(v11) => E::C, E::B(v12, v13) if v13 => E::B(4, false), _ => E::A(D(0)) }));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(3);
    show!("f5"); let _ = f5(p(5));
    show!("f5"); let _ = f5((match E::B(1, false) { E::A(v18) => 7, E::B(v19, v20) if v20 => 3, _ => 0 }));
    show!("f5"); let _ = f5(((0u8) as i32));
}

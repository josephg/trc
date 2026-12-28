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
fn f0(a0: u8) -> Vec<usize> {
    for v1 in 0..2u8 { let mut v2: Option<u8> = Some(7u8);
if true { continue }     let mut v3: i32 = 3; }
    Vec::<usize>::new()
}
fn f1(a0: (u8, usize), a1: usize, a2: u8) -> Vec<D> {
    if true { return Vec::<D>::new(); }
    ({ let mut v7: Vec<D> = Vec::new(); v7.push(D(4)); v7 })
}
fn f2() -> (u8, D) {
    show!((((match ({ for v9 in 0..3u8 { let _ = app(|_| once(|| Vec::<&'static str>::new()), 8u8);
if (4 == 0) { break } } None::<Option<u8>> }) { Some(v10) => (if true { let mut v11: usize = 5usize; let v13 = |v12: u8| { 6 }; let _ = v13(4u8); let _ = v13(4); 2u8 } else { let mut v14: Vec<D> = Vec::<D>::new(); 4u8 }), None => 2u8 }) + 1u8) % 60));
    (6u8, D(7))
}
fn f3() -> i32 {
    ((match E::B(1, false) { E::A(v15) => 0usize, E::B(v16, v17) if v17 => 0usize, _ => 5usize }) as i32)
}
fn f4() -> usize {
    2usize
}
fn f5(a0: Vec<&'static str>, a1: Vec<E>, a2: bool) -> (&'static str, E) {
    app(|_| ("yy", E::B(4, false)), 2u8)
}
fn main() {
    show!("f0"); let _ = f0(((5u8 + 3u8) % 60));
    show!("f0"); let _ = f0((if false { let _ = Vec::<D>::new(); 0u8 } else { let v5 = |v4: u8| { show!(6u8); Some(P { a: D(1), b: 1, c: D(11) }) }; let _ = v5(1u8); let _ = v5(2); let mut v6: D = D(3); 6u8 }));
    show!("f0"); let _ = f0(({ let _ = Some(6u8); 7u8 }));
    show!("f0"); let _ = f0((None::<D>).more());
    show!("f1"); let _ = f1((6u8, 8usize), 3usize, 1u8);
    show!("f1"); let _ = f1((5u8, 1usize), 8usize, 7u8);
    show!("f1"); let _ = f1((5u8, 6usize), 0usize, 8u8);
    show!("f1"); let _ = f1((8u8, 5usize), (match Some(Some(E::C)) { Some(v8) => 3usize, None => 3usize }), 4u8);
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(({ let mut v18: Vec<&'static str> = Vec::new(); v18.push(""); v18 }), ({ let mut v19: Vec<E> = Vec::new(); v19.push(E::B(7, true)); v19 }), true);
    show!("f5"); let _ = f5(({ let mut v20: Vec<&'static str> = Vec::new(); v20.push(""); v20 }), ({ let mut v21: Vec<E> = Vec::new(); v21.push(E::A(D(3))); v21 }), false);
    show!("f5"); let _ = f5(Vec::<&'static str>::new(), ({ let mut v22: Vec<E> = Vec::new(); v22.push(E::A(D(3))); v22 }), false);
    show!("f5"); let _ = f5(once(|| Vec::<&'static str>::new()), pick(false, Vec::<E>::new(), Vec::<E>::new()), true);
}

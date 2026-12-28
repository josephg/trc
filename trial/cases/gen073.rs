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
fn f0(a0: Vec<u8>, a1: D, a2: &'static str) -> Vec<u8> {
    a0
}
fn f1(a0: D) -> D {
    show!(((((("yy").len()) as i32) + 5) % 60));
    show!((((match pick(true, E::C, E::B(4, false)) { E::A(v7) => 2u8, E::B(v8, v9) if v9 => 7u8, _ => 1u8 }) + 3u8) % 60));
    D(2)
}
fn f2(a0: u8, a1: (u8, u8)) -> i32 {
    let mut v14: (D, Option<D>) = (mk(a0), (match E::B(2u8, false) { E::A(v10) => Some(D(3)), E::B(v11, v12) if v12 => (if v12 { Some(D(4)) } else { let mut v13: &'static str = "yy"; None::<D> }), _ => None::<D> }));
    7
}
fn f3(a0: usize, a1: u8, a2: bool) -> &'static str {
    let _ = (pick(((8usize) == a0), once(|| 4u8), a1), D(8));
    "yy"
}
fn f4(a0: u8, a1: E) -> u8 {
    (D(a0)).get()
}
fn f5(a0: D) -> E {
    let v25 = |v24: u8| { let _ = ({ (match pick(false, E::C, E::A(D(0))) { E::A(v26) => ({ let mut v29: Vec<E> = Vec::new(); v29.push(E::B(1, false)); v29 }), E::B(v27, v28) if v28 => Vec::<E>::new(), _ => Vec::<E>::new() }) }); None::<D> }; let _ = v25(1u8); let _ = v25(1);
    E::B(7, true)
}
fn main() {
    show!("f0"); let _ = f0(({ let mut v1: Vec<u8> = Vec::new(); v1.push(2u8); v1 }), D(2u8), "x");
    show!("f0"); let _ = f0((match E::B(4, false) { E::A(v2) => Vec::<u8>::new(), E::B(v3, v4) if v4 => Vec::<u8>::new(), _ => Vec::<u8>::new() }), D(1), "yy");
    show!("f0"); let _ = f0(({ let mut v5: Vec<u8> = Vec::new(); v5.push(8u8); v5 }), (match None::<Option<i32>> { Some(v6) => D(6), None => D(2) }), "x");
    show!("f0"); let _ = f0((if true { show!(0usize); let _ = Vec::<i32>::new(); Vec::<u8>::new() } else { let _ = E::A(D(3)); Vec::<u8>::new() }), D(5), "");
    show!("f1"); let _ = f1(D(3u8));
    show!("f1"); let _ = f1(D(1u8));
    show!("f1"); let _ = f1(mk(0u8));
    show!("f1"); let _ = f1(mk(8u8));
    show!("f2"); let _ = f2(once(|| 1u8), (if false { let _ = P { a: D(6), b: 6, c: D(16) }; let mut v15: u8 = 4u8; (6u8, 3u8) } else { (4u8, 1u8) }));
    show!("f2"); let _ = f2((8 as u8), once(|| (3u8, 5u8)));
    show!("f2"); let _ = f2(((5u8 + 4u8) % 60), (6u8, 7u8));
    show!("f2"); let _ = f2(5u8, (match E::B(7, true) { E::A(v16) => (2u8, 1u8), E::B(v17, v18) if v18 => (7u8, 8u8), _ => (7u8, 0u8) }));
    show!("f3"); let _ = f3(({ let _ = Vec::<&'static str>::new(); for v19 in 0..3u8 { let mut v20: i32 = 8;
if false { continue } } 6usize }), 5u8, false);
    show!("f3"); let _ = f3(("yy").len(), pick(false, 7u8, 3u8), false);
    show!("f3"); let _ = f3(({ let mut v21: D = D(2); 3usize }), 3u8, true);
    show!("f3"); let _ = f3((match Some("") { Some(v22) => 0usize, None => 3usize }), 4u8, false);
    show!("f4"); let _ = f4(app(|_| 4u8, 8u8), ({ E::B(7, true) }));
    show!("f4"); let _ = f4(risk(8u8), ({ E::C }));
    show!("f4"); let _ = f4(6u8, E::B(4u8, true));
    show!("f4"); let _ = f4(p(4u8), (match Some(8usize) { Some(v23) => E::C, None => E::B(4, false) }));
    show!("f5"); let _ = f5(mk(2u8));
    show!("f5"); let _ = f5((match Some(0usize) { Some(v30) => D(4), None => D(7) }));
    show!("f5"); let _ = f5(mk(4u8));
    show!("f5"); let _ = f5(mk(8u8));
}

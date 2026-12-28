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
fn f0(a0: u8) -> D {
    let mut v1: E = E::A(mk(app(|_| a0, 6u8)));
    for v2 in 0..3u8 { if (3 < 1) { break }     let v10: Vec<Vec<u8>> = (match E::A((P { a: D(5), b: 5, c: D(15) }).a) { E::A(v3) => (match once(|| E::B(7, true)) { E::A(v6) => (match Some(D(4)) { Some(v9) => Vec::<Vec<u8>>::new(), None => Vec::<Vec<u8>>::new() }), E::B(v7, v8) if v8 => Vec::<Vec<u8>>::new(), _ => Vec::<Vec<u8>>::new() }), E::B(v4, v5) if v5 => Vec::<Vec<u8>>::new(), _ => Vec::<Vec<u8>>::new() }); }
    D(6)
}
fn f1(a0: usize) -> Option<D> {
    ((Some(None::<Option<D>>))?)?
}
fn f2() -> Option<u8> {
    if ((pick(true, true, false)) && (pick(true, true, false))) { if (Some(false))? { show!(4); } else { let v14 = |v13: u8| { 6 }; let _ = v14(8u8); let _ = v14(1); }
    if true { return Some(7u8); } }
    Some(1u8)
}
fn f3(a0: D, a1: (P, bool), a2: P) -> D {
    a0
}
fn f4(a0: (usize, bool), a1: i32) -> E {
    let _ = ({ let mut v15: Vec<D> = Vec::new(); v15.push(mk(size(D(8)))); v15 });
    let v16: u8 = ({ 8u8 });
    if (match Some(D(8)) { Some(v17) => false, None => true }) { let v19 = |v18: u8| { let v20: u8 = v18; let _ = D(3); "yy" }; let _ = v19(6u8); let _ = v19(5); }
    E::B(7, true)
}
fn f5() -> Option<i32> {
    Some(2)
}
fn main() {
    show!("f0"); let _ = f0(((5usize) as u8));
    show!("f0"); let _ = f0(p(4u8));
    show!("f0"); let _ = f0((match Some(None::<u8>) { Some(v11) => 3u8, None => 3u8 }));
    show!("f0"); let _ = f0(risk(3u8));
    show!("f1"); let _ = f1((if false { 6usize } else { 7usize }));
    show!("f1"); let _ = f1((if false { show!(6); let v12: Vec<D> = Vec::<D>::new(); 7usize } else { show!("x"); 2usize }));
    show!("f1"); let _ = f1(once(|| 5usize));
    show!("f1"); let _ = f1(({ 5usize }));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(D(3u8), pick(false, (P { a: D(2), b: 2, c: D(12) }, false), (P { a: D(5), b: 5, c: D(15) }, true)), P { a: D(2), b: 2, c: D(12) });
    show!("f3"); let _ = f3(({ D(7) }), once(|| (P { a: D(7), b: 7, c: D(17) }, true)), P { a: D(8), b: 8, c: D(18) });
    show!("f3"); let _ = f3(app(|_| D(2), 5u8), (P { a: D(0), b: 0, c: D(10) }, false), P { a: D(2), b: 2, c: D(12) });
    show!("f3"); let _ = f3(pick(true, D(0), D(6)), (P { a: D(6), b: 6, c: D(16) }, true), P { a: D(3), b: 3, c: D(13) });
    show!("f4"); let _ = f4((5usize, true), ((4u8) as i32));
    show!("f4"); let _ = f4((3usize, true), 3);
    show!("f4"); let _ = f4(app(|_| (8usize, false), 0u8), ((4u8) as i32));
    show!("f4"); let _ = f4((5usize, true), 4);
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

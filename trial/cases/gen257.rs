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
fn f0() -> D {
    app(|_| D(7u8), 8u8)
}
fn f1(a0: D, a1: E) -> usize {
    pick(((1usize) < (8usize)), 1usize, 2usize)
}
fn f2(a0: u8, a1: bool) -> u8 {
    let mut v9: usize = pick(a1, (if ({ let mut v7: usize = ((8usize + (if a1 { show!(a1); show!(once(|| ({ let _ = P { c: mk(5u8), b: 1u8, a: D(8) }; 6usize }))); 2usize } else { let _ = ("yy", 6usize); 6usize })) % 60); a1 }) { 8usize } else { if a1 {  } else {  } let v8: E = E::B(1, false); 2usize }), 3usize);
    1u8
}
fn f3(a0: u8) -> Option<u8> {
    once(|| ({ None::<u8> }))
}
fn f4(a0: &'static str, a1: Vec<usize>, a2: P) -> (D, &'static str) {
    if false { return (D(4), "x"); }
    if pick(false, true, false) { return (D(2), "x"); }
    let mut v14: bool = ({ for v11 in 0..4u8 { let v12: D = D(7);
if true { break }     let mut v13: &'static str = ""; } true });
    (D(5), "yy")
}
fn f5(a0: D, a1: Option<u8>) -> Vec<D> {
    let _ = pick((((1u8) < (4u8)) && false), None::<D>, None::<D>);
    Vec::<D>::new()
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((match E::C { E::A(v1) => D(0), E::B(v2, v3) if v3 => D(4), _ => D(5) }), E::C);
    show!("f1"); let _ = f1(mk(8u8), E::A(D(3)));
    show!("f1"); let _ = f1(f0(), E::B(7u8, false));
    show!("f1"); let _ = f1((match E::C { E::A(v4) => D(8), E::B(v5, v6) if v6 => D(2), _ => D(1) }), E::B(4, false));
    show!("f2"); let _ = f2(p(4u8), pick(true, true, false));
    show!("f2"); let _ = f2(risk(5u8), (match None::<u8> { Some(v10) => true, None => true }));
    show!("f2"); let _ = f2(app(|_| 2u8, 8u8), once(|| false));
    show!("f2"); let _ = f2(((5u8 + 0u8) % 60), false);
    show!("f3"); let _ = f3(size(D(8)));
    show!("f3"); let _ = f3(f2(0u8, false));
    show!("f3"); let _ = f3(4u8);
    show!("f3"); let _ = f3((P { a: D(4), b: 4, c: D(14) }).b);
    show!("f4"); let _ = f4(p(""), ({ let mut v15: Vec<usize> = Vec::new(); v15.push(6usize); v15 }), P { a: D(6), b: 6, c: D(16) });
    show!("f4"); let _ = f4(p("x"), pick(true, Vec::<usize>::new(), Vec::<usize>::new()), P { a: D(3), b: 3, c: D(13) });
    show!("f4"); let _ = f4(({ "" }), ({ let mut v16: Vec<usize> = Vec::new(); v16.push(6usize); v16 }), P { a: D(2), b: 2, c: D(12) });
    show!("f4"); let _ = f4(({ let _ = Vec::<D>::new(); "yy" }), Vec::<usize>::new(), P { a: D(8), b: 8, c: D(18) });
    show!("f5"); let _ = f5(mk(3u8), Some(6u8));
    show!("f5"); let _ = f5((P { a: D(2), b: 2, c: D(12) }).a, Some(8u8));
    show!("f5"); let _ = f5(({ if true { show!(2);
    for v17 in 0..3u8 { if false { continue }     let _ = E::A(D(6)); } } else { show!(6u8); } let mut v18: u8 = 3u8; D(0) }), None::<u8>);
    show!("f5"); let _ = f5(f0(), ({ let _ = P { a: D(8), b: 8, c: D(18) }; Some(3u8) }));
}

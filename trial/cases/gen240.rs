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
fn f0() -> Option<P> {
    Some(app(|_| P { a: D(6), b: 6, c: D(16) }, 2u8))
}
fn f1() -> i32 {
    if ((if true { show!(app(|_| pick((7 < 3), (if true { 2usize } else { let _ = None::<u8>; show!(true); 6usize }), 7usize), 4u8)); let v1: u8 = 0u8; true } else { let v2: usize = 0usize; false }) && false) { if true { let v3: D = D(6);
    let v4: D = v3; } else { let _ = (P { a: D(6), b: 6, c: D(16) }, 6u8); }
    let mut v5: P = P { a: D(3), b: 3, c: D(13) }; } else { let mut v6: D = D(4); }
    6
}
fn f2(a0: Vec<u8>, a1: bool, a2: i32) -> P {
    let v8 = |v7: u8| { if (if a1 { a1 } else { true }) { for v9 in 0..2u8 { let mut v10: usize = 6usize;
if true { break }     show!(4); } } Vec::<bool>::new() }; let _ = v8(1u8); let _ = v8(8);
    P { a: D(1), b: 1, c: D(11) }
}
fn f3(a0: usize, a1: Option<E>, a2: Vec<i32>) -> u8 {
    (((2 as u8) + 8u8) % 60)
}
fn f4(a0: &'static str, a1: Vec<i32>, a2: Option<usize>) -> usize {
    (match E::B(7u8, true) { E::A(v15) => 6usize, E::B(v16, v17) if v17 => 0usize, _ => 0usize })
}
fn f5(a0: usize) -> &'static str {
    let v23: &'static str = ({ p("") });
    for v24 in 0..4u8 { for v25 in 0..2u8 { let mut v27: u8 = (match Some(2) { Some(v26) => v25, None => 7u8 });
    v27 = (match (match None::<usize> { Some(v28) => E::A(D(0)), None => E::A(D(6)) }) { E::A(v29) => (D(6)).eat(), E::B(v30, v31) if v31 => (D(1)).get(), _ => v25 }); }
    if true { if let Some(v32) = Some(0u8) { let _ = (P { a: D(3), b: 3, c: D(13) }, 4u8);
    let mut v33: &'static str = v23; }
    let v34: Vec<usize> = Vec::<usize>::new(); } else { if let Some(v35) = None::<u8> { let v36: u8 = 2u8;
    if true { for v37 in 0..4u8 { let mut v38: D = D(1);
    let mut v39: Vec<(D, D)> = Vec::<(D, D)>::new(); } } else { let mut v40: P = P { a: D(0), b: 0, c: D(10) }; } } } }
    "x"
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
    show!("f2"); let _ = f2(once(|| Vec::<u8>::new()), ({ true }), 6);
    show!("f2"); let _ = f2(({ let mut v11: Vec<u8> = Vec::new(); v11.push(4u8); v11 }), ((1u8) < (0u8)), 6);
    show!("f2"); let _ = f2(pick(true, Vec::<u8>::new(), Vec::<u8>::new()), false, 5);
    show!("f2"); let _ = f2(({ let mut v12: Vec<u8> = Vec::new(); v12.push(6u8); v12 }), false, 7);
    show!("f3"); let _ = f3((if true { show!("yy"); 1usize } else { let v13: u8 = 8u8; let v14: Vec<D> = Vec::<D>::new(); 5usize }), None::<E>, Vec::<i32>::new());
    show!("f3"); let _ = f3(8usize, Some(E::B(4, false)), Vec::<i32>::new());
    show!("f3"); let _ = f3(("").len(), Some(E::B(1, false)), Vec::<i32>::new());
    show!("f3"); let _ = f3(p(8usize), Some(E::B(1, false)), Vec::<i32>::new());
    show!("f4"); let _ = f4("", Vec::<i32>::new(), Some(5usize));
    show!("f4"); let _ = f4(p(""), ({ let mut v18: Vec<i32> = Vec::new(); v18.push(5); v18 }), None::<usize>);
    show!("f4"); let _ = f4(p("x"), ({ let mut v19: Vec<i32> = Vec::new(); v19.push(1); v19 }), Some(7usize));
    show!("f4"); let _ = f4("x", (match E::A(D(6)) { E::A(v20) => Vec::<i32>::new(), E::B(v21, v22) if v22 => Vec::<i32>::new(), _ => Vec::<i32>::new() }), Some(1usize));
    show!("f5"); let _ = f5(("x").len());
    show!("f5"); let _ = f5(once(|| 0usize));
    show!("f5"); let _ = f5(f4("", Vec::<i32>::new(), Some(0usize)));
    show!("f5"); let _ = f5(app(|_| 8usize, 2u8));
}

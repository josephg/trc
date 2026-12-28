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
fn f0(a0: Vec<u8>, a1: u8) -> (P, &'static str) {
    show!(p(((8usize + 8usize) % 60)));
    (P { a: D(3), b: 3, c: D(13) }, "yy")
}
fn f1() -> i32 {
    p(((2usize) as i32))
}
fn f2(a0: D) -> Vec<usize> {
    let v14: (i32, P) = (match pick(((8u8) == (1u8)), (if false { let _ = P { c: a0, b: (if !true { let _ = D(({ let v4: P = P { a: D(4), b: 4, c: D(14) }; 8u8 })); 2u8 } else { 7u8 }), a: D(0) }; for v5 in 0..2u8 { let v7 = |v6: u8| { let mut v8: Option<P> = None::<P>; let mut v9: u8 = 0u8; 2u8 }; let _ = v7(3u8); let _ = v7(0);
    let mut v10: i32 = 6; } Some((5u8, D(1))) } else { if false { let mut v11: D = D(1);
    let _ = Vec::<bool>::new(); } else { let v12: ((D, u8), E) = ((D(3), 8u8), E::C); } show!(6u8); None::<(u8, D)> }), Some((3u8, D(6)))) { Some(v13) => (4, P { a: D(1), b: 1, c: D(11) }), None => (1, P { a: D(1), b: 1, c: D(11) }) });
    Vec::<usize>::new()
}
fn f3() -> bool {
    let v21: D = mk(((((1u8) * 2u8 % 20) + ((7u8 + 0u8) % 60)) % 60));
    for v22 in 0..2u8 { let _ = (if (match ({ Some(None::<usize>) }) { Some(v23) => (match Some(2u8) { Some(v24) => true, None => false }), None => true }) { let mut v25: D = D(3); if let Some(v26) = Some(D(1)) { let mut v27: bool = true;
    let v28: (bool, bool) = (true, true); } E::C } else { E::B(1, false) });
    if true { for v29 in 0..4u8 { for v30 in 0..3u8 { if false { continue }     for v31 in 0..3u8 { let mut v32: ((P, &'static str), E) = ((P { a: D(2), b: 2, c: D(12) }, "yy"), E::A(D(3)));
    let mut v33: i32 = 6; } }
    let _ = D(4); } } }
    true
}
fn f4() -> P {
    P { c: (match E::C { E::A(v34) => D(5), E::B(v35, v36) if v36 => D(6), _ => D(0) }), b: 3u8, a: D(5) }
}
fn f5(a0: P, a1: P, a2: u8) -> usize {
    (if false { for v37 in 0..4u8 { let mut v38: Vec<usize> = Vec::<usize>::new();
    v38 = Vec::<usize>::new(); } 1usize } else { let v40 = |v39: u8| { show!("x"); 3u8 }; let _ = v40(7u8); let _ = v40(5); 5usize })
}
fn main() {
    show!("f0"); let _ = f0(({ let mut v1: Vec<u8> = Vec::new(); v1.push(0u8); v1 }), (P { a: D(7), b: 7, c: D(17) }).b);
    show!("f0"); let _ = f0(pick(true, Vec::<u8>::new(), Vec::<u8>::new()), 5u8);
    show!("f0"); let _ = f0(({ let mut v2: Vec<u8> = Vec::new(); v2.push(3u8); v2 }), ((8usize) as u8));
    show!("f0"); let _ = f0(({ let mut v3: Vec<u8> = Vec::new(); v3.push(6u8); v3 }), 6u8);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(({ let _ = D(7); for v15 in 0..4u8 { let v16: u8 = 7u8;
    let mut v17: i32 = 7; } D(7) }));
    show!("f2"); let _ = f2(D(7u8));
    show!("f2"); let _ = f2((match E::A(D(0)) { E::A(v18) => D(6), E::B(v19, v20) if v20 => D(8), _ => D(4) }));
    show!("f2"); let _ = f2((P { a: D(2), b: 2, c: D(12) }).a);
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((if true { let v41: D = D(5); let _ = None::<&'static str>; P { a: D(2), b: 2, c: D(12) } } else { P { a: D(1), b: 1, c: D(11) } }), P { a: D(3), b: 3, c: D(13) }, 4u8);
    show!("f5"); let _ = f5(P { c: D(1), b: 7u8, a: D(4) }, P { a: D(7), b: 7, c: D(17) }, 8u8);
    show!("f5"); let _ = f5(P { c: D(5), b: 3u8, a: D(6) }, P { a: D(1), b: 1, c: D(11) }, 4u8);
    show!("f5"); let _ = f5(P { c: D(7), b: 7u8, a: D(8) }, P { a: D(0), b: 0, c: D(10) }, 7u8);
}

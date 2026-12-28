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
fn f0(a0: D, a1: (D, D)) -> u8 {
    if let Some(v1) = (if once(|| false) { Some("") } else { if ((0usize) == (1usize)) { return 4u8; } None::<&'static str> }) { if let Some(v2) = Some(6) { if let Some(v3) = None::<bool> { show!(8u8);
    let mut v4: ((bool, E), D) = ((true, E::C), D(0)); }
    let v5: u8 = 2u8; } }
    7u8
}
fn f1(a0: E) -> usize {
    let mut v8: D = (P { c: once(|| D(2)), b: (if false { show!(pick(((6usize) < (6usize)), 7, 0)); 3u8 } else { let _ = (1u8, 0u8); 6u8 }), a: D(0) }).a;
    1usize
}
fn f2() -> P {
    (match E::B(3u8, false) { E::A(v9) => P { a: D(4), b: 4, c: D(14) }, E::B(v10, v11) if v11 => P { a: D(4), b: 4, c: D(14) }, _ => P { a: D(5), b: 5, c: D(15) } })
}
fn f3(a0: Vec<u8>, a1: Vec<usize>) -> D {
    let v21: D = (match E::B(f0(D(4), (D(7), D(3))), (match Some(4) { Some(v12) => false, None => true })) { E::A(v13) => v13, E::B(v14, v15) if v15 => (match (Some(7u8)).map(|v16| 4u8) { Some(v17) => (P { a: D(8), b: 8, c: D(18) }).a, None => mk(3u8) }), _ => (match E::A(D(6)) { E::A(v18) => mk(0u8), E::B(v19, v20) if v20 => D(0), _ => D(1) }) });
    D(5)
}
fn f4(a0: E, a1: u8, a2: Vec<usize>) -> (usize, u8) {
    (2usize, a1)
}
fn f5(a0: i32) -> D {
    D(({ 5u8 }))
}
fn main() {
    show!("f0"); let _ = f0(pick(false, D(7), D(5)), (D(7), D(1)));
    show!("f0"); let _ = f0(mk(5u8), (D(4), D(8)));
    show!("f0"); let _ = f0(D(0u8), (D(6), D(4)));
    show!("f0"); let _ = f0(mk(6u8), (if true { for v6 in 0..4u8 { let _ = Some(4u8);
    let _ = (7u8, 4u8); } let mut v7: usize = 0usize; (D(1), D(4)) } else { (D(4), D(6)) }));
    show!("f1"); let _ = f1(E::A(D(1)));
    show!("f1"); let _ = f1(E::A(D(7)));
    show!("f1"); let _ = f1(E::A(D(3)));
    show!("f1"); let _ = f1(E::A(D(8)));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((match E::C { E::A(v22) => Vec::<u8>::new(), E::B(v23, v24) if v24 => Vec::<u8>::new(), _ => Vec::<u8>::new() }), Vec::<usize>::new());
    show!("f3"); let _ = f3(({ let mut v25: Vec<u8> = Vec::new(); v25.push(0u8); v25 }), ({ let mut v26: Vec<usize> = Vec::new(); v26.push(3usize); v26 }));
    show!("f3"); let _ = f3(({ let mut v27: Vec<u8> = Vec::new(); v27.push(5u8); v27 }), once(|| Vec::<usize>::new()));
    show!("f3"); let _ = f3(({ let mut v28: Vec<u8> = Vec::new(); v28.push(4u8); v28 }), (match E::B(7, true) { E::A(v29) => Vec::<usize>::new(), E::B(v30, v31) if v31 => Vec::<usize>::new(), _ => Vec::<usize>::new() }));
    show!("f4"); let _ = f4(E::B(2u8, false), 5u8, Vec::<usize>::new());
    show!("f4"); let _ = f4((match None::<Option<i32>> { Some(v32) => E::B(7, true), None => E::B(4, false) }), 3u8, Vec::<usize>::new());
    show!("f4"); let _ = f4(pick(true, E::A(D(6)), E::A(D(3))), 5u8, Vec::<usize>::new());
    show!("f4"); let _ = f4(E::B(5u8, true), 8u8, Vec::<usize>::new());
    show!("f5"); let _ = f5((match E::B(7, true) { E::A(v33) => 3, E::B(v34, v35) if v35 => 0, _ => 3 }));
    show!("f5"); let _ = f5(({ for v36 in 0..4u8 { let _ = ("", true);
    let _ = (7, 5); } 2 }));
    show!("f5"); let _ = f5((match Some(0u8) { Some(v37) => 5, None => 6 }));
    show!("f5"); let _ = f5(8);
}

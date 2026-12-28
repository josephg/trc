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
fn f0(a0: &'static str, a1: Vec<bool>) -> usize {
    show!(5usize);
    let v4: usize = pick(((false || true) || (match Some((6, P { a: D(7), b: 7, c: D(17) })) { Some(v1) => false, None => false })), 2usize, (if (true || true) { let mut v2: D = D(6); 6usize } else { let mut v3: u8 = 7u8; 8usize }));
    6usize
}
fn f1(a0: Vec<i32>, a1: (D, u8), a2: bool) -> D {
    (if a2 { for v9 in 0..3u8 { let mut v10: E = E::C;
    let mut v11: E = v10; } D(0) } else { let mut v12: &'static str = "yy"; D(0) })
}
fn f2(a0: bool, a1: Option<P>, a2: D) -> u8 {
    if let Some(v15) = app(|_| Some(Some(0u8)), 8u8) { let _ = ({ show!(a0); Vec::<bool>::new() });
    let mut v16: P = P { a: D(4), b: 4, c: D(14) }; }
    8u8
}
fn f3(a0: usize, a1: i32) -> D {
    let mut v17: D = once(|| mk(((0u8 + 5u8) % 60)));
    v17
}
fn f4(a0: D, a1: Vec<u8>, a2: D) -> Vec<&'static str> {
    let _ = a1;
    ({ let mut v21: Vec<&'static str> = Vec::new(); v21.push(p("")); v21 })
}
fn f5(a0: u8, a1: Vec<u8>) -> bool {
    let mut v38: D = (if (match (if true { if let Some(v27) = pick(true, None::<u8>, None::<u8>) { let _ = ({ let mut v28: Vec<u8> = Vec::new(); v28.push((match Some(5usize) { Some(v29) => P { a: D(3), b: 3, c: D(13) }, None => P { a: D(4), b: 4, c: D(14) } }).b); v28 }); } Some("yy") } else { if (match Some(5) { Some(v30) => false, None => true }) { return (if false { let v33: D = (match (match Some((false, P { a: D(4), b: 4, c: D(14) })) { Some(v31) => Some(D(1)), None => Some(D(8)) }) { Some(v32) => v32, None => mk(pick(false, 1u8, 4u8)) }); if (if (false && false) { let _ = P { c: v33, b: pick(true, a0, ((5u8) * 0u8 % 20)), a: mk(once(|| a0)) }; (match Some("") { Some(v34) => true, None => true }) } else { (match None::<D> { Some(v35) => true, None => true }) }) { let mut v36: u8 = 6u8;
    show!(2); } false } else { true }); } Some("yy") }) { Some(v37) => true, None => true }) { D(0) } else { D(3) });
    true
}
fn main() {
    show!("f0"); let _ = f0(p("yy"), ({ let mut v5: Vec<bool> = Vec::new(); v5.push(true); v5 }));
    show!("f0"); let _ = f0(p("x"), ({ let mut v6: Vec<bool> = Vec::new(); v6.push(true); v6 }));
    show!("f0"); let _ = f0(p(""), ({ let _ = Some(4u8); let mut v7: bool = false; Vec::<bool>::new() }));
    show!("f0"); let _ = f0((match None::<u8> { Some(v8) => "x", None => "" }), Vec::<bool>::new());
    show!("f1"); let _ = f1(pick(true, Vec::<i32>::new(), Vec::<i32>::new()), (D(7), 8u8), true);
    show!("f1"); let _ = f1(({ let mut v13: Vec<i32> = Vec::new(); v13.push(1); v13 }), (D(1), 1u8), false);
    show!("f1"); let _ = f1(Vec::<i32>::new(), (D(4), 2u8), true);
    show!("f1"); let _ = f1(({ let mut v14: Vec<i32> = Vec::new(); v14.push(4); v14 }), (D(6), 7u8), true);
    show!("f2"); let _ = f2(true, Some(P { a: D(4), b: 4, c: D(14) }), D(3));
    show!("f2"); let _ = f2(((1usize) < (1usize)), None::<P>, D(1));
    show!("f2"); let _ = f2(false, Some(P { a: D(8), b: 8, c: D(18) }), D(3));
    show!("f2"); let _ = f2((true && true), Some(P { a: D(6), b: 6, c: D(16) }), D(7));
    show!("f3"); let _ = f3((match E::B(4, false) { E::A(v18) => 0usize, E::B(v19, v20) if v20 => 6usize, _ => 5usize }), 2);
    show!("f3"); let _ = f3(p(1usize), ((6u8) as i32));
    show!("f3"); let _ = f3(((8u8) as usize), ((5usize) as i32));
    show!("f3"); let _ = f3((if true { 5usize } else { 2usize }), 2);
    show!("f4"); let _ = f4(mk(3u8), ({ let mut v22: Vec<u8> = Vec::new(); v22.push(7u8); v22 }), D(4));
    show!("f4"); let _ = f4(mk(5u8), (match E::A(D(6)) { E::A(v23) => Vec::<u8>::new(), E::B(v24, v25) if v25 => Vec::<u8>::new(), _ => Vec::<u8>::new() }), D(8));
    show!("f4"); let _ = f4(pick(false, D(5), D(8)), Vec::<u8>::new(), D(5));
    show!("f4"); let _ = f4((P { a: D(4), b: 4, c: D(14) }).a, (match Some(D(4)) { Some(v26) => Vec::<u8>::new(), None => Vec::<u8>::new() }), D(2));
    show!("f5"); let _ = f5(pick(true, 3u8, 1u8), Vec::<u8>::new());
    show!("f5"); let _ = f5(app(|_| 0u8, 5u8), ({ let mut v39: Vec<u8> = Vec::new(); v39.push(3u8); v39 }));
    show!("f5"); let _ = f5((P { a: D(3), b: 3, c: D(13) }).b, Vec::<u8>::new());
    show!("f5"); let _ = f5((match None::<E> { Some(v40) => 2u8, None => 4u8 }), Vec::<u8>::new());
}

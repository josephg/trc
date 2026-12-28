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
fn f0(a0: bool, a1: (E, D)) -> i32 {
    let v13: P = P { c: D((7 as u8)), b: 3u8, a: ({ let v3: Vec<Vec<D>> = ({ let mut v1: Vec<Vec<D>> = Vec::new(); v1.push(({ let mut v2: Vec<D> = Vec::new(); v2.push(D(2u8)); v2 })); v1 }); let v5 = |v4: u8| { let v7 = |v6: u8| { if !a0 { let mut v8: (usize, (i32, u8)) = (((3usize + pick(false, 2usize, 6usize)) % 60), pick(a0, (2, 6u8), (6, v4)));
    let v11: P = (match (None::<u8>).map(|v9| once(|| 0usize)) { Some(v10) => pick(a0, P { c: D(3), b: 7u8, a: D(0) }, P { c: D(7), b: 5u8, a: D(3) }), None => P { c: D(v6), b: v6, a: D(1) } }); } else {  } let v12: u8 = 0u8; (D(4), 8u8) }; let _ = v7(4u8); let _ = v7(0); let _ = P { a: D(3), b: 3, c: D(13) }; 6usize }; let _ = v5(8u8); let _ = v5(6); D(6) }) };
    8
}
fn f1(a0: (D, D), a1: bool, a2: u8) -> D {
    for v14 in 0..2u8 { let mut v15: D = D(a2);
    let mut v16: E = E::A(D(0)); }
    D(8)
}
fn f2(a0: Vec<&'static str>, a1: P) -> Vec<i32> {
    let mut v20: bool = ((match (match None::<(usize, u8)> { Some(v18) => Some(Vec::<i32>::new()), None => Some(Vec::<i32>::new()) }) { Some(v19) => (false || true), None => (true || false) }) && ((8 as usize) == (4 as usize)));
    Vec::<i32>::new()
}
fn f3() -> Vec<u8> {
    (match (match Some(0u8) { Some(v25) => Some((P { a: D(1), b: 1, c: D(11) }, D(8))), None => Some((P { a: D(5), b: 5, c: D(15) }, D(1))) }) { Some(v26) => Vec::<u8>::new(), None => Vec::<u8>::new() })
}
fn f4(a0: usize) -> &'static str {
    (match ({ let v28 = |v27: u8| { D(3) }; let _ = v28(3u8); let _ = v28(8); E::B(4, false) }) { E::A(v29) => "", E::B(v30, v31) if v31 => "yy", _ => "x" })
}
fn f5(a0: bool) -> P {
    ({ P { a: D(8), b: 8, c: D(18) } })
}
fn main() {
    show!("f0"); let _ = f0(true, (E::C, D(5)));
    show!("f0"); let _ = f0(once(|| false), (E::A(D(6)), D(7)));
    show!("f0"); let _ = f0((true || true), (E::A(D(0)), D(2)));
    show!("f0"); let _ = f0(((5u8) == (1u8)), (E::C, D(5)));
    show!("f1"); let _ = f1((D(5), D(2)), false, 3u8);
    show!("f1"); let _ = f1((D(8), D(2)), (true && false), 0u8);
    show!("f1"); let _ = f1((match Some(false) { Some(v17) => (D(5), D(1)), None => (D(6), D(0)) }), true, 1u8);
    show!("f1"); let _ = f1(({ (D(4), D(2)) }), !false, 0u8);
    show!("f2"); let _ = f2((if true { Vec::<&'static str>::new() } else { let v22 = |v21: u8| { let mut v23: D = D(6); P { a: D(3), b: 3, c: D(13) } }; let _ = v22(2u8); let _ = v22(2); let _ = None::<E>; Vec::<&'static str>::new() }), P { a: D(0), b: 0, c: D(10) });
    show!("f2"); let _ = f2(Vec::<&'static str>::new(), once(|| P { a: D(1), b: 1, c: D(11) }));
    show!("f2"); let _ = f2(pick(true, Vec::<&'static str>::new(), Vec::<&'static str>::new()), P { a: D(4), b: 4, c: D(14) });
    show!("f2"); let _ = f2(({ let mut v24: Vec<&'static str> = Vec::new(); v24.push("x"); v24 }), pick(true, P { a: D(1), b: 1, c: D(11) }, P { a: D(5), b: 5, c: D(15) }));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((match E::B(1, false) { E::A(v32) => 1usize, E::B(v33, v34) if v34 => 0usize, _ => 0usize }));
    show!("f4"); let _ = f4(3usize);
    show!("f4"); let _ = f4(((1usize + 1usize) % 60));
    show!("f4"); let _ = f4(p(3usize));
    show!("f5"); let _ = f5((false || false));
    show!("f5"); let _ = f5(((1usize) < (8usize)));
    show!("f5"); let _ = f5(once(|| false));
    show!("f5"); let _ = f5(((7u8) == (7u8)));
}

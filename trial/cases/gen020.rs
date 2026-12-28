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
fn f0() -> i32 {
    let mut v10: usize = ({ let _ = mk((Some(D(5))).more()); let mut v9: i32 = (match ({ Some(Vec::<usize>::new()) }) { Some(v1) => ((8 + 0) % 60), None => (((if false { show!((((({ 0 }) + (match E::A(D(6)) { E::A(v2) => 2, E::B(v3, v4) if v4 => 8, _ => 8 })) % 60) * 0 % 20)); if false { return (match E::A(D(6)) { E::A(v5) => 5, E::B(v6, v7) if v7 => 2, _ => 7 }); } 1 } else { let mut v8: E = pick(({ (true || true) }), E::C, E::A(D(0))); 6 }) + 1) % 60) }); 2usize });
    5
}
fn f1(a0: E, a1: u8, a2: P) -> P {
    let v11: P = a2;
    let mut v17: (i32, u8) = (((((5usize) as i32) + (if true { let v13 = |v12: u8| { let mut v14: usize = 8usize; D(5) }; let _ = v13(7u8); let _ = v13(2); let v15: E = a0; 0 } else { let v16: Vec<(u8, E)> = Vec::<(u8, E)>::new(); 0 })) % 60), 1u8);
    P { a: D(1), b: 1, c: D(11) }
}
fn f2(a0: E, a1: Option<bool>) -> u8 {
    let mut v23: u8 = ({ let v22 = |v21: u8| { let _ = D(v21); 2 }; let _ = v22(4u8); let _ = v22(4); pick(((1u8) < (2u8)), ((5u8 + 8u8) % 60), once(|| 8u8)) });
    v23
}
fn f3(a0: Option<D>) -> u8 {
    let mut v33: E = (match E::A(mk(8u8)) { E::A(v27) => E::B((P { a: D(6), b: 6, c: D(16) }).b, (match E::B(7, true) { E::A(v30) => true, E::B(v31, v32) if v32 => v32, _ => true })), E::B(v28, v29) if v29 => ({ let _ = mk(v28); E::C }), _ => E::C });
    0u8
}
fn f4(a0: Vec<D>, a1: (D, bool)) -> u8 {
    ({ let mut v34: &'static str = "yy"; 5u8 })
}
fn f5() -> E {
    E::A(app(|_| D(6), 6u8))
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(E::A(D(2)), (match Some(1) { Some(v18) => 2u8, None => 5u8 }), P { a: D(2), b: 2, c: D(12) });
    show!("f1"); let _ = f1(E::A(D(8)), 1u8, P { a: D(8), b: 8, c: D(18) });
    show!("f1"); let _ = f1((match None::<D> { Some(v19) => E::C, None => E::B(1, false) }), 0u8, P { a: D(4), b: 4, c: D(14) });
    show!("f1"); let _ = f1((match Some(D(5)) { Some(v20) => E::C, None => E::A(D(0)) }), 2u8, P { a: D(3), b: 3, c: D(13) });
    show!("f2"); let _ = f2(E::A(D(0)), pick(false, None::<bool>, Some(true)));
    show!("f2"); let _ = f2((match E::A(D(0)) { E::A(v24) => E::A(D(6)), E::B(v25, v26) if v26 => E::A(D(6)), _ => E::B(7, true) }), Some(true));
    show!("f2"); let _ = f2(E::B(7u8, true), Some(false));
    show!("f2"); let _ = f2(once(|| E::A(D(3))), Some(true));
    show!("f3"); let _ = f3(Some(D(0)));
    show!("f3"); let _ = f3(Some(D(7)));
    show!("f3"); let _ = f3(Some(D(7)));
    show!("f3"); let _ = f3(Some(D(8)));
    show!("f4"); let _ = f4(({ let mut v35: Vec<D> = Vec::new(); v35.push(D(3)); v35 }), (match Some((7usize, 5u8)) { Some(v36) => (D(0), false), None => (D(4), false) }));
    show!("f4"); let _ = f4((match E::A(D(0)) { E::A(v37) => Vec::<D>::new(), E::B(v38, v39) if v39 => Vec::<D>::new(), _ => Vec::<D>::new() }), (D(4), false));
    show!("f4"); let _ = f4(app(|_| Vec::<D>::new(), 3u8), pick(true, (D(1), false), (D(7), true)));
    show!("f4"); let _ = f4(({ let mut v40: Vec<D> = Vec::new(); v40.push(D(1)); v40 }), (if true { if true { let v41: P = P { a: D(1), b: 1, c: D(11) };
    let v43 = |v42: u8| { let v44: (Option<D>, D) = (Some(D(8)), D(7)); show!(false); (8usize, true) }; let _ = v43(3u8); let _ = v43(7); } (D(5), true) } else { show!(0u8); (D(8), true) }));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

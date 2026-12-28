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
fn f0(a0: u8) -> Vec<P> {
    ({ let mut v1: Vec<P> = Vec::new(); v1.push(({ P { a: D(2), b: 2, c: D(12) } })); v1 })
}
fn f1() -> Option<i32> {
    let v9: (D, Vec<u8>) = (match once(|| app(|_| E::C, 3u8)) { E::A(v6) => (mk(1u8), Vec::<u8>::new()), E::B(v7, v8) if v8 => (D(2), Vec::<u8>::new()), _ => (D(6), Vec::<u8>::new()) });
    Some(5)
}
fn f2() -> Option<i32> {
    let v16: P = ({ let mut v13: &'static str = ({ (match E::A(D(0)) { E::A(v10) => None::<&'static str>, E::B(v11, v12) if v12 => None::<&'static str>, _ => Some("x") })? }); for v14 in 0..4u8 { let mut v15: E = E::C;
    v13 = "yy"; } P { a: D(2), b: 2, c: D(12) } });
    Some(7)
}
fn f3() -> u8 {
    risk(6u8)
}
fn f4(a0: Vec<u8>, a1: Option<u8>) -> &'static str {
    let _ = E::A(pick((if true { let _ = ({ let mut v17: Vec<u8> = Vec::new(); v17.push((match E::C { E::A(v18) => (if false { show!(4); 6u8 } else { if false { for v21 in 0..4u8 { let v23 = |v22: u8| { 1usize }; let _ = v23(5u8); let _ = v23(1);
if true { continue }     let v24: D = D(1); } } 5u8 }), E::B(v19, v20) if v20 => 4u8, _ => 7u8 })); v17 }); let v25: Vec<Option<bool>> = Vec::<Option<bool>>::new(); true } else { false }), D(0), D(6)));
    ""
}
fn f5(a0: P) -> Option<D> {
    let v28: D = mk(f3());
    app(|_| Some(D(7)), 5u8)
}
fn main() {
    show!("f0"); let _ = f0(((0u8 + 1u8) % 60));
    show!("f0"); let _ = f0((match E::C { E::A(v2) => 4u8, E::B(v3, v4) if v4 => 8u8, _ => 8u8 }));
    show!("f0"); let _ = f0((match Some((2u8, 0usize)) { Some(v5) => 4u8, None => 0u8 }));
    show!("f0"); let _ = f0(risk(1u8));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(pick(false, Vec::<u8>::new(), Vec::<u8>::new()), Some(7u8));
    show!("f4"); let _ = f4(({ let mut v26: Vec<u8> = Vec::new(); v26.push(2u8); v26 }), (Some(2u8)).map(|v27| 5u8));
    show!("f4"); let _ = f4(once(|| Vec::<u8>::new()), Some(7u8));
    show!("f4"); let _ = f4((if false { show!(false); let _ = E::C; Vec::<u8>::new() } else { show!(5u8); Vec::<u8>::new() }), Some(3u8));
    show!("f5"); let _ = f5(once(|| P { a: D(4), b: 4, c: D(14) }));
    show!("f5"); let _ = f5(P { c: D(6), b: 0u8, a: D(3) });
    show!("f5"); let _ = f5(P { a: D(1), b: 1, c: D(11) });
    show!("f5"); let _ = f5(P { c: D(2), b: 8u8, a: D(0) });
}

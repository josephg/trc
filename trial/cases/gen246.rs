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
fn f0(a0: u8, a1: i32, a2: E) -> Vec<i32> {
    let mut v10: Vec<Vec<P>> = pick(!(match E::A(D(3)) { E::A(v1) => true, E::B(v2, v3) if v3 => false, _ => true }), ({ let mut v4: Vec<Vec<P>> = Vec::new(); v4.push((match Some(1usize) { Some(v5) => Vec::<P>::new(), None => Vec::<P>::new() })); v4 }), ({ let mut v6: Vec<Vec<P>> = Vec::new(); v6.push((match E::C { E::A(v7) => Vec::<P>::new(), E::B(v8, v9) if v9 => Vec::<P>::new(), _ => Vec::<P>::new() })); v6 }));
    Vec::<i32>::new()
}
fn f1(a0: E, a1: (usize, u8), a2: i32) -> D {
    (match a0 { E::A(v15) => v15, E::B(v16, v17) if v17 => D(6u8), _ => D(7) })
}
fn f2(a0: P) -> Vec<D> {
    (match None::<bool> { Some(v22) => Vec::<D>::new(), None => Vec::<D>::new() })
}
fn f3(a0: &'static str, a1: Vec<E>) -> u8 {
    ({ 4u8 })
}
fn f4(a0: &'static str, a1: Vec<E>, a2: Vec<u8>) -> Vec<P> {
    ({ let mut v28: Vec<P> = Vec::new(); v28.push(P { c: D(3), b: 6u8, a: D(3) }); v28 })
}
fn f5(a0: (D, usize)) -> D {
    mk(risk(7u8))
}
fn main() {
    show!("f0"); let _ = f0((match E::A(D(3)) { E::A(v11) => 5u8, E::B(v12, v13) if v13 => 7u8, _ => 3u8 }), 8, E::A(D(0)));
    show!("f0"); let _ = f0(risk(2u8), ((5 + 0) % 60), E::B(1, false));
    show!("f0"); let _ = f0(risk(4u8), (5 * 5 % 20), E::C);
    show!("f0"); let _ = f0((if true { show!(true); let _ = P { a: D(5), b: 5, c: D(15) }; 5u8 } else { show!(7u8); let mut v14: &'static str = ""; 7u8 }), 1, E::C);
    show!("f1"); let _ = f1((match E::B(1, false) { E::A(v18) => E::A(D(0)), E::B(v19, v20) if v20 => E::A(D(6)), _ => E::A(D(0)) }), (3usize, 1u8), 0);
    show!("f1"); let _ = f1(E::A(D(2)), (match Some(2u8) { Some(v21) => (4usize, 6u8), None => (0usize, 7u8) }), 2);
    show!("f1"); let _ = f1(E::A(D(6)), app(|_| (8usize, 6u8), 5u8), 5);
    show!("f1"); let _ = f1(E::B(1u8, false), (7usize, 4u8), 4);
    show!("f2"); let _ = f2(P { c: D(6), b: 3u8, a: D(7) });
    show!("f2"); let _ = f2(P { a: D(0), b: 0, c: D(10) });
    show!("f2"); let _ = f2(P { c: D(1), b: 8u8, a: D(2) });
    show!("f2"); let _ = f2((if true { P { a: D(5), b: 5, c: D(15) } } else { let _ = None::<usize>; P { a: D(7), b: 7, c: D(17) } }));
    show!("f3"); let _ = f3(app(|_| "yy", 1u8), once(|| Vec::<E>::new()));
    show!("f3"); let _ = f3((match E::C { E::A(v23) => "", E::B(v24, v25) if v25 => "x", _ => "x" }), Vec::<E>::new());
    show!("f3"); let _ = f3(p("yy"), ({ let mut v26: Vec<E> = Vec::new(); v26.push(E::B(4, false)); v26 }));
    show!("f3"); let _ = f3((match Some(Vec::<usize>::new()) { Some(v27) => "yy", None => "" }), Vec::<E>::new());
    show!("f4"); let _ = f4((match E::A(D(3)) { E::A(v29) => "x", E::B(v30, v31) if v31 => "x", _ => "x" }), Vec::<E>::new(), Vec::<u8>::new());
    show!("f4"); let _ = f4(p("yy"), (if true { let v32: bool = true; let v34 = |v33: u8| { v32 }; let _ = v34(5u8); let _ = v34(6); Vec::<E>::new() } else { let _ = Vec::<P>::new(); Vec::<E>::new() }), Vec::<u8>::new());
    show!("f4"); let _ = f4(p("yy"), ({ let _ = D(7); Vec::<E>::new() }), Vec::<u8>::new());
    show!("f4"); let _ = f4(p(""), ({ let mut v35: Vec<E> = Vec::new(); v35.push(E::C); v35 }), Vec::<u8>::new());
    show!("f5"); let _ = f5((D(3), 4usize));
    show!("f5"); let _ = f5((D(5), 7usize));
    show!("f5"); let _ = f5(app(|_| (D(3), 1usize), 3u8));
    show!("f5"); let _ = f5(once(|| (D(0), 7usize)));
}

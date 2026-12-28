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
fn f0(a0: bool, a1: usize) -> Vec<E> {
    app(|_| ({ let mut v1: Vec<E> = Vec::new(); v1.push(E::B(7, true)); v1 }), 4u8)
}
fn f1() -> D {
    if pick(true, true, false) { if let Some(v5) = None::<Option<D>> { let mut v6: E = E::A(D(0));
    let mut v7: bool = false; }
    if true { let v9 = |v8: u8| { show!(v8); (4usize, P { a: D(2), b: 2, c: D(12) }) }; let _ = v9(0u8); let _ = v9(2);
    let mut v10: i32 = 1; } else { if false { return D(1); } } }
    D(2)
}
fn f2() -> (bool, P) {
    (match (if true { Some(true) } else { None::<bool> }) { Some(v11) => (false, P { a: D(2), b: 2, c: D(12) }), None => (true, P { a: D(0), b: 0, c: D(10) }) })
}
fn f3(a0: P, a1: (E, u8)) -> E {
    let _ = (match Some(({ if let Some(v12) = Some(((0usize) * 0usize % 20)) { let mut v13: usize = v12;
    if (match E::A(D(6)) { E::A(v14) => true, E::B(v15, v16) if v16 => false, _ => true }) { return E::A(D(8)); } } E::A(D(0)) })) { Some(v17) => D(7), None => D(6) });
    E::A(D(0))
}
fn f4(a0: (bool, u8), a1: &'static str) -> u8 {
    if let Some(v25) = (match (match E::A(D(0)) { E::A(v21) => None::<i32>, E::B(v22, v23) if v23 => Some(2), _ => None::<i32> }) { Some(v24) => Some(Vec::<D>::new()), None => Some(Vec::<D>::new()) }) { let _ = D(7);
    let mut v26: (u8, &'static str) = (5u8, "yy"); }
    2u8
}
fn f5(a0: (u8, D)) -> E {
    app(|_| E::B(3u8, true), 7u8)
}
fn main() {
    show!("f0"); let _ = f0(pick(false, false, false), 0usize);
    show!("f0"); let _ = f0(once(|| false), pick(true, 1usize, 8usize));
    show!("f0"); let _ = f0((if true { let mut v2: Vec<i32> = Vec::<i32>::new(); let v4 = |v3: u8| { if false { show!("");
    show!(true); } else { show!(2usize); } Vec::<i32>::new() }; let _ = v4(1u8); let _ = v4(5); true } else { show!(false); true }), 1usize);
    show!("f0"); let _ = f0((false || true), 5usize);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(({ let mut v18: u8 = 1u8; P { a: D(2), b: 2, c: D(12) } }), (E::C, 1u8));
    show!("f3"); let _ = f3(P { a: D(1), b: 1, c: D(11) }, (match Some(true) { Some(v19) => (E::A(D(0)), 6u8), None => (E::B(1, false), 3u8) }));
    show!("f3"); let _ = f3(P { c: D(7), b: 4u8, a: D(7) }, (E::B(4, false), 4u8));
    show!("f3"); let _ = f3((match Some(D(8)) { Some(v20) => P { a: D(2), b: 2, c: D(12) }, None => P { a: D(0), b: 0, c: D(10) } }), (E::A(D(3)), 2u8));
    show!("f4"); let _ = f4((match Some(D(4)) { Some(v27) => (true, 3u8), None => (false, 1u8) }), "x");
    show!("f4"); let _ = f4((true, 8u8), p("x"));
    show!("f4"); let _ = f4((false, 5u8), "");
    show!("f4"); let _ = f4(app(|_| (true, 1u8), 1u8), "");
    show!("f5"); let _ = f5((8u8, D(1)));
    show!("f5"); let _ = f5((0u8, D(1)));
    show!("f5"); let _ = f5((match None::<Option<u8>> { Some(v28) => (4u8, D(6)), None => (8u8, D(2)) }));
    show!("f5"); let _ = f5((match None::<Vec<bool>> { Some(v29) => (8u8, D(2)), None => (2u8, D(4)) }));
}

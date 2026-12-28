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
fn f0() -> Vec<u8> {
    ({ let mut v1: Vec<u8> = Vec::new(); v1.push(p(2u8)); v1 })
}
fn f1() -> bool {
    !false
}
fn f2(a0: usize, a1: P, a2: bool) -> &'static str {
    if (if a2 { a2 } else { let _ = a1; (true && a2) }) { let v6: D = mk((match ({ show!(""); let v2: (D, (u8, usize)) = (D(5), (3u8, 8usize)); E::B(4, false) }) { E::A(v3) => 0u8, E::B(v4, v5) if v5 => v4, _ => 7u8 }));
    if false { return "x"; } } else { let _ = D(6); }
    "x"
}
fn f3(a0: Vec<i32>, a1: Vec<D>) -> bool {
    let v15: D = mk((P { a: D(4), b: 4, c: D(14) }).b);
    f1()
}
fn f4() -> bool {
    if let Some(v23) = app(|_| ({ Some(7u8) }), 7u8) { if let Some(v24) = None::<i32> { let mut v25: P = P { a: D(7), b: 7, c: D(17) };
    show!(v23); } }
    false
}
fn f5(a0: i32) -> E {
    (if once(|| false) { let mut v26: &'static str = ""; E::B(7, true) } else { E::A(D(6)) })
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
    show!("f2"); let _ = f2(("yy").len(), ({ let v7: Vec<Vec<D>> = Vec::<Vec<D>>::new(); let v9 = |v8: u8| { let v10: &'static str = "yy"; P { a: D(4), b: 4, c: D(14) } }; let _ = v9(6u8); let _ = v9(0); P { a: D(4), b: 4, c: D(14) } }), true);
    show!("f2"); let _ = f2(pick(true, 8usize, 4usize), P { a: D(5), b: 5, c: D(15) }, false);
    show!("f2"); let _ = f2(1usize, (match E::C { E::A(v11) => P { a: D(6), b: 6, c: D(16) }, E::B(v12, v13) if v13 => P { a: D(4), b: 4, c: D(14) }, _ => P { a: D(1), b: 1, c: D(11) } }), false);
    show!("f2"); let _ = f2((match None::<P> { Some(v14) => 8usize, None => 8usize }), P { a: D(8), b: 8, c: D(18) }, false);
    show!("f3"); let _ = f3((if false { let _ = Vec::<u8>::new(); Vec::<i32>::new() } else { for v16 in 0..2u8 { let v18 = |v17: u8| { 3usize }; let _ = v18(1u8); let _ = v18(6);
if true { continue }     show!(v16); } Vec::<i32>::new() }), Vec::<D>::new());
    show!("f3"); let _ = f3(once(|| Vec::<i32>::new()), ({ let mut v19: Vec<D> = Vec::new(); v19.push(D(0)); v19 }));
    show!("f3"); let _ = f3(({ let mut v20: Vec<i32> = Vec::new(); v20.push(7); v20 }), ({ let mut v21: Vec<D> = Vec::new(); v21.push(D(1)); v21 }));
    show!("f3"); let _ = f3(Vec::<i32>::new(), (match Some(D(4)) { Some(v22) => Vec::<D>::new(), None => Vec::<D>::new() }));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(pick(true, 8, 7));
    show!("f5"); let _ = f5(((0u8) as i32));
    show!("f5"); let _ = f5(app(|_| 7, 4u8));
    show!("f5"); let _ = f5(p(5));
}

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
fn f0(a0: u8, a1: P) -> D {
    (if (a0 < (4u8)) { if let Some(v1) = None::<D> { for v2 in 0..2u8 { show!(4usize); }
    if let Some(v3) = Some("yy") {  } } D(2) } else { let _ = D(3); if true { show!(true);
    let mut v4: P = a1; } else {  } D(6) })
}
fn f1(a0: &'static str) -> (D, &'static str) {
    let mut v11: &'static str = p("x");
    v11 = v11;
    for v12 in 0..4u8 { if let Some(v18) = (if pick(true, false, true) { let mut v13: &'static str = a0; let v15 = |v14: u8| { show!(4usize); let v17 = |v16: u8| { Vec::<u8>::new() }; let _ = v17(6u8); let _ = v17(8); D(1) }; let _ = v15(4u8); let _ = v15(4); Some((P { a: D(6), b: 6, c: D(16) }, P { a: D(8), b: 8, c: D(18) })) } else { None::<(P, P)> }) { v11 = v11;
    let mut v19: Option<usize> = None::<usize>; }
    let v20: Vec<D> = Vec::<D>::new(); }
    (D(3), "")
}
fn f2() -> D {
    (match ({ None::<&'static str> }) { Some(v22) => D(7), None => D(7) })
}
fn f3() -> D {
    let _ = ({ for v23 in 0..3u8 { let _ = ("yy", D(5));
    let mut v24: P = P { a: D(5), b: 5, c: D(15) }; } Vec::<P>::new() });
    D(8)
}
fn f4(a0: (D, i32), a1: i32) -> Vec<D> {
    (match app(|_| E::C, 7u8) { E::A(v25) => Vec::<D>::new(), E::B(v26, v27) if v27 => Vec::<D>::new(), _ => Vec::<D>::new() })
}
fn f5(a0: Option<&'static str>) -> usize {
    (match Some(8usize) { Some(v28) => 3usize, None => 1usize })
}
fn main() {
    show!("f0"); let _ = f0(once(|| 7u8), P { c: D(8), b: 7u8, a: D(4) });
    show!("f0"); let _ = f0((if true { 8u8 } else { let _ = D(4); if true { let v5: Vec<Option<D>> = Vec::<Option<D>>::new();
    for v6 in 0..2u8 { let _ = (8u8, 0);
if false { continue }     let _ = ("yy", D(4)); } } else { if true { let mut v7: D = D(1);
    let v8: D = D(2); } } 3u8 }), P { a: D(1), b: 1, c: D(11) });
    show!("f0"); let _ = f0(((8usize) as u8), (if true { for v9 in 0..4u8 { let v10: Vec<&'static str> = Vec::<&'static str>::new();
if true { continue } } P { a: D(1), b: 1, c: D(11) } } else { show!("x"); P { a: D(7), b: 7, c: D(17) } }));
    show!("f0"); let _ = f0(app(|_| 1u8, 6u8), P { c: D(0), b: 7u8, a: D(1) });
    show!("f1"); let _ = f1(p(""));
    show!("f1"); let _ = f1(pick(true, "yy", ""));
    show!("f1"); let _ = f1("x");
    show!("f1"); let _ = f1((match Some("") { Some(v21) => v21, None => "" }));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((D(0), 7), 3);
    show!("f4"); let _ = f4(pick(true, (D(7), 6), (D(1), 1)), 2);
    show!("f4"); let _ = f4((D(7), 6), 6);
    show!("f4"); let _ = f4((D(3), 5), ((4 + 8) % 60));
    show!("f5"); let _ = f5((Some(5u8)).map(|v29| ""));
    show!("f5"); let _ = f5(Some("yy"));
    show!("f5"); let _ = f5(Some("x"));
    show!("f5"); let _ = f5(Some("yy"));
}

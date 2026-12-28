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
fn f0(a0: i32, a1: u8, a2: Option<&'static str>) -> u8 {
    let v2: Vec<Option<D>> = ({ let mut v1: Vec<Option<D>> = Vec::new(); v1.push(app(|_| Some(D(2)), 5u8)); v1 });
    let mut v3: &'static str = p("yy");
    if ((3usize) < (6usize)) { return 2u8; }
    4u8
}
fn f1() -> u8 {
    if true { for v4 in 0..2u8 { let mut v5: (bool, (u8, D)) = ({ ({ (false, (6u8, D(3))) }) });
    let mut v6: u8 = v4; }
    if true { return 6u8; } }
    0u8
}
fn f2() -> D {
    let _ = ({ let _ = (P { c: (match Some(E::A(D(3))) { Some(v7) => D(6), None => D(8) }), b: 1u8, a: D(4) }).c; let v9 = |v8: u8| { Vec::<D>::new() }; let _ = v9(3u8); let _ = v9(7); (6u8, D(2)) });
    D(4)
}
fn f3(a0: Vec<i32>, a1: u8) -> &'static str {
    app(|_| "x", 4u8)
}
fn f4(a0: P) -> Option<usize> {
    if let Some(v17) = (None::<u8>).map(|v16| 8) { show!(p(""));
    let mut v19: Vec<u8> = (match Some((E::A(D(6)), 5u8)) { Some(v18) => Some(Vec::<u8>::new()), None => None::<Vec<u8>> })?; }
    let _ = pick((if ({ false }) { ((7u8) == (7u8)) } else { (match E::A(D(0)) { E::A(v20) => true, E::B(v21, v22) if v22 => false, _ => true }) }), ({ let mut v23: Vec<&'static str> = Vec::new(); v23.push((if false { let v25: &'static str = f3(({ let mut v24: Vec<i32> = Vec::new(); v24.push(3); v24 }), 4u8); "yy" } else { let mut v29: bool = !(match E::A(D(8)) { E::A(v26) => false, E::B(v27, v28) if v28 => v28, _ => true }); "yy" })); v23 }), Vec::<&'static str>::new());
    None::<usize>
}
fn f5(a0: u8, a1: u8) -> i32 {
    ((p(4) + ((1u8) as i32)) % 60)
}
fn main() {
    show!("f0"); let _ = f0(pick(true, 1, 4), 1u8, None::<&'static str>);
    show!("f0"); let _ = f0(p(4), app(|_| 2u8, 8u8), Some("x"));
    show!("f0"); let _ = f0(((2usize) as i32), pick(true, 2u8, 2u8), None::<&'static str>);
    show!("f0"); let _ = f0(0, ({ 4u8 }), None::<&'static str>);
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(app(|_| Vec::<i32>::new(), 8u8), (4 as u8));
    show!("f3"); let _ = f3(({ let mut v10: Vec<i32> = Vec::new(); v10.push(3); v10 }), (match None::<Vec<bool>> { Some(v11) => 2u8, None => 0u8 }));
    show!("f3"); let _ = f3(({ let mut v12: Vec<i32> = Vec::new(); v12.push(6); v12 }), (match E::B(4, false) { E::A(v13) => 6u8, E::B(v14, v15) if v15 => 3u8, _ => 3u8 }));
    show!("f3"); let _ = f3(Vec::<i32>::new(), risk(6u8));
    show!("f4"); let _ = f4(app(|_| P { a: D(3), b: 3, c: D(13) }, 4u8));
    show!("f4"); let _ = f4((if true { P { a: D(2), b: 2, c: D(12) } } else { let mut v30: D = D(1); P { a: D(1), b: 1, c: D(11) } }));
    show!("f4"); let _ = f4((match Some(0usize) { Some(v31) => P { a: D(3), b: 3, c: D(13) }, None => P { a: D(4), b: 4, c: D(14) } }));
    show!("f4"); let _ = f4(P { c: D(0), b: 8u8, a: D(5) });
    show!("f5"); let _ = f5((P { a: D(7), b: 7, c: D(17) }).b, pick(true, 8u8, 7u8));
    show!("f5"); let _ = f5(((1u8 + 8u8) % 60), 3u8);
    show!("f5"); let _ = f5(((7u8) * 8u8 % 20), pick(false, 3u8, 3u8));
    show!("f5"); let _ = f5(risk(0u8), (if true { for v32 in 0..4u8 { for v33 in 0..2u8 { let mut v34: i32 = 0;
    let mut v35: (Vec<E>, bool) = (Vec::<E>::new(), true); }
    show!(v32); } 5u8 } else { if false { let v36: i32 = 6; } else { let _ = E::A(D(0)); } 1u8 }));
}

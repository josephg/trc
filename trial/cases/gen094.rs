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
fn f0(a0: (D, D)) -> D {
    let _ = E::A((match E::A(D(7)) { E::A(v1) => v1, E::B(v2, v3) if v3 => D(3u8), _ => pick(true, D(3), D(4)) }));
    show!((if (((8u8) == (5u8)) && (7 < 1)) { 0u8 } else { let _ = Vec::<usize>::new(); 2u8 }));
    D(7)
}
fn f1() -> P {
    for v5 in 0..2u8 { if let Some(v6) = None::<D> { let mut v7: D = v6;
    let mut v8: Vec<bool> = Vec::<bool>::new(); } }
    P { a: D(1), b: 1, c: D(11) }
}
fn f2(a0: &'static str, a1: bool) -> &'static str {
    ({ if a1 { return a0; } a0 })
}
fn f3() -> u8 {
    let v10 = |v9: u8| { let v13: Option<D> = Some((if true { if pick(false, false, false) { let v11: Vec<(&'static str, bool)> = Vec::<(&'static str, bool)>::new();
    let _ = D(8); } else { show!(true); } D(8) } else { let v12: u8 = v9; D(0) })); let _ = P { a: D(5), b: 5, c: D(15) }; None::<&'static str> }; let _ = v10(8u8); let _ = v10(6);
    1u8
}
fn f4() -> Option<P> {
    show!((((P { c: D(0), b: 3u8, a: D(1) }).b + 6u8) % 60));
    None::<P>
}
fn f5() -> Option<P> {
    for v14 in 0..3u8 {  }
    let v16 = |v15: u8| { ((("x").len() + pick(true, 2usize, 1usize)) % 60) }; let _ = v16(8u8); let _ = v16(5);
    let _ = P { c: (if true { let mut v17: usize = 0usize; let mut v19: Vec<D> = app(|_| ({ let mut v18: Vec<D> = Vec::new(); v18.push(D(1)); v18 }), 8u8); D(4) } else { D(4) }), b: ((1u8 + 5u8) % 60), a: (if true { show!(((((5 + 4) % 60) + (((8 + 4) % 60) * 1 % 20)) % 60)); let v22: bool = ({ let v21 = |v20: u8| { let _ = Vec::<usize>::new(); None::<bool> }; let _ = v21(8u8); let _ = v21(1); None::<bool> })?; D(8) } else { let v23: ((D, &'static str), P) = ((D(8), "yy"), P { a: D(5), b: 5, c: D(15) }); D(5) }) };
    None::<P>
}
fn main() {
    show!("f0"); let _ = f0((D(8), D(7)));
    show!("f0"); let _ = f0((D(8), D(3)));
    show!("f0"); let _ = f0(app(|_| (D(1), D(0)), 8u8));
    show!("f0"); let _ = f0((match Some(Vec::<u8>::new()) { Some(v4) => (D(8), D(8)), None => (D(5), D(4)) }));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(pick(false, "", "x"), false);
    show!("f2"); let _ = f2(p("yy"), !false);
    show!("f2"); let _ = f2(pick(true, "yy", "yy"), false);
    show!("f2"); let _ = f2(({ let _ = D(4); "x" }), true);
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

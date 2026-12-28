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
fn f0(a0: u8, a1: D) -> (bool, bool) {
    let mut v1: u8 = a0;
    if (5 < 1) { return once(|| (true, true)); }
    (true, true)
}
fn f1(a0: i32) -> bool {
    (((8u8) as usize) == (6usize))
}
fn f2() -> Vec<&'static str> {
    let v13: P = app(|_| P { c: D(8), b: 1u8, a: D(8) }, 0u8);
    Vec::<&'static str>::new()
}
fn f3() -> (i32, D) {
    (match E::B(4, false) { E::A(v14) => (2, D(1)), E::B(v15, v16) if v16 => (8, D(1)), _ => (7, D(6)) })
}
fn f4(a0: bool, a1: Option<i32>, a2: usize) -> D {
    let v18 = |v17: u8| { 4 }; let _ = v18(5u8); let _ = v18(3);
    if a0 { let _ = ({ let mut v19: Vec<&'static str> = Vec::new(); v19.push((if f1(4) { p("yy") } else { let v21 = |v20: u8| { Some(v20) }; let _ = v21(4u8); let _ = v21(8); p("") })); v19 });
    if let Some(v27) = (if a0 { let mut v22: i32 = ((a2 as i32) * 7 % 20); Some(E::B(1, false)) } else { let v23: usize = a2; (match E::A(D(3)) { E::A(v24) => Some(E::B(4, false)), E::B(v25, v26) if v26 => Some(E::C), _ => Some(E::A(D(0))) }) }) { if pick(a0, a0, a0) { return app(|_| D(3), 3u8); }
    let mut v29: Option<P> = Some(P { c: (match Some(0usize) { Some(v28) => D(7), None => D(3) }), b: 1u8, a: D(2) }); } }
    D(2)
}
fn f5() -> D {
    let v33: Vec<u8> = ({ let mut v32: Vec<u8> = Vec::new(); v32.push((P { c: D(5), b: 4u8, a: D(6) }).b); v32 });
    if let Some(v34) = Some(app(|_| Vec::<usize>::new(), 0u8)) { for v35 in 0..4u8 { let _ = (5u8, E::B(1, false));
if false { continue }     show!(""); }
    let v37 = |v36: u8| { let mut v38: Vec<u8> = Vec::<u8>::new(); for v39 in 0..3u8 { show!(false);
if true { break }     show!(2u8); } 3usize }; let _ = v37(6u8); let _ = v37(3); }
    D(4)
}
fn main() {
    show!("f0"); let _ = f0((match None::<D> { Some(v2) => 7u8, None => 6u8 }), D(3));
    show!("f0"); let _ = f0((if true { let mut v3: E = E::B(1, false); 4u8 } else { for v4 in 0..2u8 { let _ = E::C;
    let mut v5: i32 = 6; } let v7 = |v6: u8| { "x" }; let _ = v7(2u8); let _ = v7(2); 2u8 }), D(5));
    show!("f0"); let _ = f0(risk(4u8), D(3u8));
    show!("f0"); let _ = f0(3u8, app(|_| D(7), 1u8));
    show!("f1"); let _ = f1(({ 1 }));
    show!("f1"); let _ = f1(({ let mut v8: u8 = 0u8; if true { if true { let _ = D(4);
    let v9: Option<(usize, u8)> = Some((7usize, 2u8)); } else { let v10: E = E::B(4, false); } } else { let v11: u8 = 6u8; } 3 }));
    show!("f1"); let _ = f1(((6 + 3) % 60));
    show!("f1"); let _ = f1((match Some(2u8) { Some(v12) => 8, None => 2 }));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(!false, (match None::<(D, bool)> { Some(v30) => Some(3), None => Some(0) }), 3usize);
    show!("f4"); let _ = f4(!false, pick(false, Some(6), None::<i32>), 7usize);
    show!("f4"); let _ = f4(((7u8) == (0u8)), Some(3), 8usize);
    show!("f4"); let _ = f4(true, (Some(7u8)).map(|v31| 5), 4usize);
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

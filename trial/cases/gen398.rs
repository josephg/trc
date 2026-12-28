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
fn f0(a0: Option<P>, a1: D, a2: D) -> D {
    let mut v1: ((u8, P), u8) = (pick(true, (4u8, P { a: D(2), b: 2, c: D(12) }), (1u8, P { a: D(8), b: 8, c: D(18) })), 0u8);
    a2
}
fn f1(a0: u8) -> (u8, u8) {
    let v6 = |v5: u8| { (((3u8) as i32), pick(false, 7usize, 4usize)) }; let _ = v6(5u8); let _ = v6(0);
    ({ for v7 in 0..4u8 { for v8 in 0..4u8 { if true {  }
if true { continue }     let mut v9: P = P { a: D(2), b: 2, c: D(12) }; } } (2u8, 5u8) })
}
fn f2() -> Vec<i32> {
    if app(|_| true, 2u8) { return ({ let mut v10: Vec<i32> = Vec::new(); v10.push(0); v10 }); }
    Vec::<i32>::new()
}
fn f3(a0: u8, a1: E, a2: E) -> D {
    let v14: &'static str = (match a2 { E::A(v11) => p(""), E::B(v12, v13) if v13 => "x", _ => "x" });
    D(8)
}
fn f4(a0: (bool, D)) -> u8 {
    if (match (match None::<Option<bool>> { Some(v16) => E::B(4, false), None => E::C }) { E::A(v17) => once(|| true), E::B(v18, v19) if v19 => v19, _ => (6 < 4) }) { let v22: Vec<Vec<u8>> = ({ ({ let mut v20: Vec<Vec<u8>> = Vec::new(); v20.push(({ let mut v21: Vec<u8> = Vec::new(); v21.push(1u8); v21 })); v20 }) });
    if false { let v24 = |v23: u8| { P { a: D(2), b: 2, c: D(12) } }; let _ = v24(7u8); let _ = v24(5); } }
    0u8
}
fn f5(a0: E, a1: u8, a2: bool) -> Option<E> {
    if let Some(v32) = Some(({ if let Some(v28) = (match Some("x") { Some(v26) => Some(4), None => (Some(1u8)).map(|v27| 6) }) { let mut v30: P = P { c: once(|| (if a2 { let _ = Some(a2); let _ = Some("yy"); D(1) } else { let mut v29: D = D(2); D(7) })), b: a1, a: D(5) };
    let _ = D(1); } let mut v31: u8 = 7u8; (P { a: D(5), b: 5, c: D(15) }, E::B(7, true)) })) { let mut v33: i32 = 4;
    let v35 = |v34: u8| { Some(4usize) }; let _ = v35(6u8); let _ = v35(5); }
    Some(E::C)
}
fn main() {
    show!("f0"); let _ = f0(Some(P { a: D(6), b: 6, c: D(16) }), (match None::<u8> { Some(v2) => D(4), None => D(6) }), D(1));
    show!("f0"); let _ = f0((if false { None::<P> } else { Some(P { a: D(3), b: 3, c: D(13) }) }), D(1), D(0));
    show!("f0"); let _ = f0(app(|_| Some(P { a: D(0), b: 0, c: D(10) }), 3u8), (if true { let mut v3: Vec<bool> = Vec::<bool>::new(); D(6) } else { let v4: u8 = 6u8; show!("x"); D(5) }), D(1));
    show!("f0"); let _ = f0(Some(P { a: D(4), b: 4, c: D(14) }), mk(0u8), D(5));
    show!("f1"); let _ = f1(once(|| 2u8));
    show!("f1"); let _ = f1(3u8);
    show!("f1"); let _ = f1(app(|_| 2u8, 1u8));
    show!("f1"); let _ = f1(((6u8 + 2u8) % 60));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(app(|_| 5u8, 5u8), E::A(D(3)), E::A(D(0)));
    show!("f3"); let _ = f3(((3u8 + 4u8) % 60), E::C, E::A(D(3)));
    show!("f3"); let _ = f3((match None::<Option<i32>> { Some(v15) => 6u8, None => 6u8 }), E::C, E::B(4, false));
    show!("f3"); let _ = f3((D(7)).eat(), E::C, E::C);
    show!("f4"); let _ = f4(once(|| (true, D(7))));
    show!("f4"); let _ = f4((match Some(Some(D(4))) { Some(v25) => (true, D(2)), None => (false, D(7)) }));
    show!("f4"); let _ = f4((false, D(5)));
    show!("f4"); let _ = f4((false, D(0)));
    show!("f5"); let _ = f5(E::B(2u8, false), 6u8, true);
    show!("f5"); let _ = f5((match E::A(D(6)) { E::A(v36) => E::A(D(3)), E::B(v37, v38) if v38 => E::C, _ => E::B(1, false) }), 5u8, true);
    show!("f5"); let _ = f5(E::A(D(2)), ({ if true { let _ = D(4);
    show!(true); } 7u8 }), true);
    show!("f5"); let _ = f5(({ let _ = (D(4), 1u8); let v39: u8 = 1u8; E::A(D(6)) }), 1u8, false);
}

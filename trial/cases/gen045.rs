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
fn f0(a0: P) -> u8 {
    let v4: Option<Option<D>> = Some(pick(!false, (match E::C { E::A(v1) => Some(D(3)), E::B(v2, v3) if v3 => None::<D>, _ => None::<D> }), Some(D(5))));
    6u8
}
fn f1() -> usize {
    let mut v9: bool = ((!(false && false)) || (pick((match Some(Vec::<E>::new()) { Some(v8) => true, None => false }), true, (true && false))));
    (if once(|| true) { 8usize } else { let v10: (bool, Option<bool>) = (false, None::<bool>); 3usize })
}
fn f2() -> Vec<D> {
    show!(((("yy").len() + 5usize) % 60));
    Vec::<D>::new()
}
fn f3(a0: E) -> i32 {
    ((match E::C { E::A(v11) => 8, E::B(v12, v13) if v13 => 1, _ => 8 }) * 0 % 20)
}
fn f4() -> P {
    let v22: Vec<u8> = (match E::A(D(6)) { E::A(v14) => ({ let mut v17: Vec<u8> = Vec::new(); v17.push(((1u8) * 1u8 % 20)); v17 }), E::B(v15, v16) if v16 => (match once(|| E::C) { E::A(v18) => (match Some(0usize) { Some(v21) => Vec::<u8>::new(), None => Vec::<u8>::new() }), E::B(v19, v20) if v20 => pick(v20, Vec::<u8>::new(), Vec::<u8>::new()), _ => Vec::<u8>::new() }), _ => Vec::<u8>::new() });
    P { a: D(0), b: 0, c: D(10) }
}
fn f5() -> (D, P) {
    let mut v24: D = pick(((pick(true, true, true)) && ((5u8) == (4u8))), D(once(|| 1u8)), (match Some(1usize) { Some(v23) => (P { a: D(6), b: 6, c: D(16) }).c, None => mk(3u8) }));
    let mut v33: Vec<Vec<i32>> = (match (if false { E::C } else { E::C }) { E::A(v25) => ({ let mut v28: Vec<Vec<i32>> = Vec::new(); v28.push(Vec::<i32>::new()); v28 }), E::B(v26, v27) if v27 => ({ let mut v29: u8 = v26; ({ let mut v30: Vec<Vec<i32>> = Vec::new(); v30.push(Vec::<i32>::new()); v30 }) }), _ => ({ let mut v31: Vec<Vec<i32>> = Vec::new(); v31.push((match None::<bool> { Some(v32) => Vec::<i32>::new(), None => Vec::<i32>::new() })); v31 }) });
    v33.push(({ let mut v34: Vec<i32> = Vec::new(); v34.push(((4u8) as i32)); v34 }));
    if (match Some(None::<D>) { Some(v35) => ((1usize) == (7usize)), None => !false }) { for v36 in 0..2u8 { if let Some(v38) = once(|| (None::<u8>).map(|v37| v36)) { if (((3usize) < (7usize)) && true) { let _ = E::A(D(3));
    v33.push(Vec::<i32>::new()); }
    if let Some(v39) = Some(D(4)) { let mut v40: &'static str = "yy";
    if false { v33 = Vec::<Vec<i32>>::new();
    let _ = Vec::<i32>::new(); } } }
if true { continue }     let mut v41: i32 = 4; }
    let v42: E = E::B(1, false); } else { v33 = Vec::<Vec<i32>>::new(); }
    (D(0), P { a: D(2), b: 2, c: D(12) })
}
fn main() {
    show!("f0"); let _ = f0(P { c: D(3), b: 3u8, a: D(1) });
    show!("f0"); let _ = f0((match E::B(7, true) { E::A(v5) => P { a: D(3), b: 3, c: D(13) }, E::B(v6, v7) if v7 => P { a: D(4), b: 4, c: D(14) }, _ => P { a: D(4), b: 4, c: D(14) } }));
    show!("f0"); let _ = f0(once(|| P { a: D(1), b: 1, c: D(11) }));
    show!("f0"); let _ = f0(P { c: D(4), b: 4u8, a: D(5) });
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(E::B(7u8, false));
    show!("f3"); let _ = f3(E::A(D(0)));
    show!("f3"); let _ = f3(pick(false, E::C, E::C));
    show!("f3"); let _ = f3(pick(true, E::A(D(0)), E::B(4, false)));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

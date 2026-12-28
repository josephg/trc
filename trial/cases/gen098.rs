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
fn f0() -> bool {
    for v1 in 0..2u8 { let mut v2: bool = ((!true) && ((("").len()) == ({ 8usize })));
    let _ = (match (match (match E::B(7, true) { E::A(v3) => Some(D(0)), E::B(v4, v5) if v5 => None::<D>, _ => Some(D(7)) }) { Some(v6) => Some(Vec::<u8>::new()), None => (match Some(P { a: D(1), b: 1, c: D(11) }) { Some(v7) => Some(Vec::<u8>::new()), None => Some(Vec::<u8>::new()) }) }) { Some(v8) => once(|| (Some(8u8)).map(|v9| 4)), None => Some(3) }); }
    let _ = Some(D(8u8));
    false
}
fn f1(a0: D, a1: E, a2: Option<D>) -> P {
    pick(((5usize) < (2usize)), P { a: D(2), b: 2, c: D(12) }, P { a: D(3), b: 3, c: D(13) })
}
fn f2(a0: u8, a1: D) -> E {
    let _ = pick(true, None::<bool>, Some(false));
    let mut v19: Option<i32> = (if (true && true) { for v16 in 0..4u8 { let mut v17: bool = ((4usize) < (7usize));
    v17 = false; } Some(5u8) } else { if false { return E::C; } let mut v18: D = a1; None::<u8> }).map(|v15| 5);
    E::C
}
fn f3(a0: Option<bool>, a1: usize) -> Option<u8> {
    Some(0u8)
}
fn f4(a0: Vec<usize>) -> E {
    let _ = P { c: mk(p(2u8)), b: (((7u8 + 0u8) % 60) * 5u8 % 20), a: (if (false && true) { for v27 in 0..3u8 { show!(1);
if true { break }     if true {  } } let v28: u8 = 5u8; D(8) } else { if let Some(v29) = Some(None::<i32>) { for v30 in 0..2u8 { if let Some(v31) = Some(0u8) { if let Some(v32) = None::<bool> { show!(v32);
    let _ = D(1); } }
    let v34 = |v33: u8| { "" }; let _ = v34(3u8); let _ = v34(5); } } D(5) }) };
    E::B(1, false)
}
fn f5() -> P {
    pick(f0(), P { c: D(3), b: 0u8, a: D(2) }, P { a: D(5), b: 5, c: D(15) })
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1(mk(0u8), E::A(D(6)), Some(D(5)));
    show!("f1"); let _ = f1(mk(4u8), (match Some((7u8, D(5))) { Some(v10) => E::B(7, true), None => E::B(4, false) }), Some(D(3)));
    show!("f1"); let _ = f1((if true { let mut v11: Option<&'static str> = None::<&'static str>; D(8) } else { let _ = Vec::<D>::new(); let _ = P { a: D(8), b: 8, c: D(18) }; D(6) }), E::C, None::<D>);
    show!("f1"); let _ = f1((match E::C { E::A(v12) => D(0), E::B(v13, v14) if v14 => D(7), _ => D(0) }), E::C, Some(D(8)));
    show!("f2"); let _ = f2(({ let _ = P { a: D(6), b: 6, c: D(16) }; show!(5u8); 1u8 }), D(5));
    show!("f2"); let _ = f2(8u8, D(5u8));
    show!("f2"); let _ = f2(5u8, (P { a: D(6), b: 6, c: D(16) }).c);
    show!("f2"); let _ = f2(((5u8 + 2u8) % 60), D(5));
    show!("f3"); let _ = f3(None::<bool>, (match E::C { E::A(v20) => 1usize, E::B(v21, v22) if v22 => 1usize, _ => 4usize }));
    show!("f3"); let _ = f3(pick(true, Some(false), None::<bool>), 5usize);
    show!("f3"); let _ = f3(({ show!(7); if false { let v23: D = D(7);
    let v24: P = P { a: D(2), b: 2, c: D(12) }; } else { let v26 = |v25: u8| { Some(true) }; let _ = v26(0u8); let _ = v26(6); } None::<bool> }), 7usize);
    show!("f3"); let _ = f3((if false { Some(false) } else { Some(true) }), 8usize);
    show!("f4"); let _ = f4(({ let mut v35: Vec<usize> = Vec::new(); v35.push(3usize); v35 }));
    show!("f4"); let _ = f4(({ let mut v36: Vec<usize> = Vec::new(); v36.push(0usize); v36 }));
    show!("f4"); let _ = f4((match E::B(7, true) { E::A(v37) => Vec::<usize>::new(), E::B(v38, v39) if v39 => Vec::<usize>::new(), _ => Vec::<usize>::new() }));
    show!("f4"); let _ = f4(({ let mut v40: Vec<usize> = Vec::new(); v40.push(0usize); v40 }));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

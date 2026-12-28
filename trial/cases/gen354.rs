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
fn f0(a0: Vec<&'static str>) -> E {
    let v1: D = mk(risk(p(0u8)));
    let v3: bool = pick((((4u8) * 4u8 % 20) == (3u8)), ((match None::<Vec<E>> { Some(v2) => 6usize, None => 6usize }) == (8usize)), true);
    E::B(4, false)
}
fn f1(a0: Option<D>, a1: usize, a2: Vec<u8>) -> D {
    let v9 = |v8: u8| { for v10 in 0..3u8 { show!("");
    let v12 = |v11: u8| { "" }; let _ = v12(3u8); let _ = v12(5); } let _ = (false, D(2)); true }; let _ = v9(7u8); let _ = v9(5);
    D(5)
}
fn f2(a0: D, a1: Vec<P>) -> bool {
    let _ = once(|| E::B(8u8, ({ true })));
    if (match Some(D(6)) { Some(v22) => true, None => false }) { return !true; }
    (({ if let Some(v23) = Some(1u8) { if let Some(v24) = Some(Vec::<&'static str>::new()) { if let Some(v25) = Some(Vec::<usize>::new()) { let v27 = |v26: u8| { v26 }; let _ = v27(6u8); let _ = v27(3);
    let v28: u8 = v23; }
    show!(true); }
    let mut v29: D = D(8); } true }) && false)
}
fn f3(a0: usize) -> usize {
    let mut v50: Vec<&'static str> = ({ (match (if true { if (6 == (match E::B(7, true) { E::A(v35) => 2, E::B(v36, v37) if v37 => 7, _ => 3 })) { show!(0u8); } else { let v39 = |v38: u8| { for v40 in 0..3u8 { show!(a0);
if true { break }     let _ = None::<bool>; } let v42 = |v41: u8| { E::C }; let _ = v42(1u8); let _ = v42(1); v38 }; let _ = v39(3u8); let _ = v39(0); } let v43: Option<Option<bool>> = Some(None::<bool>); E::B(1, false) } else { if let Some(v44) = None::<bool> { if let Some(v45) = Some(5u8) { if false {  }
    let mut v46: Vec<Option<D>> = Vec::<Option<D>>::new(); }
    show!(a0); } E::A(D(3)) }) { E::A(v47) => Vec::<&'static str>::new(), E::B(v48, v49) if v49 => Vec::<&'static str>::new(), _ => Vec::<&'static str>::new() }) });
    4usize
}
fn f4() -> u8 {
    ({ ({ show!(true); 1u8 }) })
}
fn f5(a0: P, a1: u8) -> D {
    let v54: usize = ({ f3(p(0usize)) });
    let v55: u8 = risk(p(2u8));
    let _ = E::A(D((if false { show!(1u8); for v56 in 0..4u8 { if true { continue } } a1 } else { let mut v57: bool = true; 8u8 })));
    D(3)
}
fn main() {
    show!("f0"); let _ = f0((if false { let v4: u8 = 4u8; Vec::<&'static str>::new() } else { let mut v5: E = E::B(1, false); Vec::<&'static str>::new() }));
    show!("f0"); let _ = f0(once(|| Vec::<&'static str>::new()));
    show!("f0"); let _ = f0(({ let mut v6: Vec<&'static str> = Vec::new(); v6.push(""); v6 }));
    show!("f0"); let _ = f0(({ let mut v7: Vec<Vec<u8>> = Vec::<Vec<u8>>::new(); Vec::<&'static str>::new() }));
    show!("f1"); let _ = f1((match Some(8u8) { Some(v13) => Some(D(3)), None => None::<D> }), 2usize, Vec::<u8>::new());
    show!("f1"); let _ = f1((if false { let _ = Some(D(2)); None::<D> } else { for v14 in 0..4u8 { let _ = P { a: D(4), b: 4, c: D(14) };
    let mut v15: u8 = v14; } let v17 = |v16: u8| { let _ = Some(D(8)); show!(7); P { a: D(5), b: 5, c: D(15) } }; let _ = v17(5u8); let _ = v17(3); Some(D(3)) }), 0usize, Vec::<u8>::new());
    show!("f1"); let _ = f1((match E::B(7, true) { E::A(v18) => Some(D(0)), E::B(v19, v20) if v20 => Some(D(1)), _ => Some(D(5)) }), 2usize, Vec::<u8>::new());
    show!("f1"); let _ = f1(None::<D>, (match Some(D(5)) { Some(v21) => 2usize, None => 8usize }), Vec::<u8>::new());
    show!("f2"); let _ = f2(D(2u8), Vec::<P>::new());
    show!("f2"); let _ = f2((match E::B(4, false) { E::A(v30) => D(0), E::B(v31, v32) if v32 => D(1), _ => D(4) }), Vec::<P>::new());
    show!("f2"); let _ = f2(mk(1u8), ({ let mut v33: Vec<P> = Vec::new(); v33.push(P { a: D(5), b: 5, c: D(15) }); v33 }));
    show!("f2"); let _ = f2(({ D(3) }), ({ let mut v34: Vec<P> = Vec::new(); v34.push(P { a: D(6), b: 6, c: D(16) }); v34 }));
    show!("f3"); let _ = f3(pick(true, 7usize, 6usize));
    show!("f3"); let _ = f3(((2usize) * 5usize % 20));
    show!("f3"); let _ = f3(("").len());
    show!("f3"); let _ = f3((match E::B(4, false) { E::A(v51) => 0usize, E::B(v52, v53) if v53 => 5usize, _ => 0usize }));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(P { c: D(3), b: 0u8, a: D(4) }, 8u8);
    show!("f5"); let _ = f5(P { c: D(1), b: 6u8, a: D(6) }, 7u8);
    show!("f5"); let _ = f5(P { a: D(3), b: 3, c: D(13) }, ({ 6u8 }));
    show!("f5"); let _ = f5((if true { let _ = D(1); P { a: D(1), b: 1, c: D(11) } } else { let _ = ("", D(6)); P { a: D(2), b: 2, c: D(12) } }), 4u8);
}

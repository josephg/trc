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
fn f0(a0: bool, a1: u8) -> i32 {
    if (if a0 { let mut v1: bool = a0; a0 } else { if app(|_| a0, 2u8) { let mut v2: u8 = once(|| p(a1));
    show!(pick(a0, ((app(|_| 0usize, 6u8) + 3usize) % 60), (2 as usize))); } else { let mut v3: Vec<usize> = Vec::<usize>::new(); } true }) { let mut v4: ((D, usize), Option<u8>) = ((D(4), 5usize), None::<u8>);
    if false { if a0 { let v5: D = D(2);
    if false { return 4; } } else { let mut v6: P = P { a: D(6), b: 6, c: D(16) }; }
    let v7: u8 = 0u8; } else { let mut v8: E = E::C; } }
    4
}
fn f1(a0: Vec<D>) -> D {
    if (2 == 5) { return (match None::<Option<D>> { Some(v14) => D(4), None => D(5) }); }
    if let Some(v15) = app(|_| Some((P { a: D(7), b: 7, c: D(17) }, D(5))), 6u8) { let _ = (match (if (match E::C { E::A(v16) => true, E::B(v17, v18) if v18 => true, _ => false }) { let _ = D(2); None::<(u8, u8)> } else { let mut v19: Option<i32> = Some(6); let v20: D = D(5); Some((7u8, 6u8)) }) { Some(v21) => (E::C, 8u8), None => (E::A(D(3)), 6u8) });
    let mut v22: u8 = 3u8; }
    D(6)
}
fn f2(a0: usize, a1: (D, D)) -> u8 {
    pick(((6u8) == (2u8)), 7u8, 4u8)
}
fn f3(a0: &'static str, a1: D, a2: i32) -> usize {
    ((("yy").len()) * 1usize % 20)
}
fn f4(a0: E, a1: D) -> u8 {
    show!(({ if true { return risk(5u8); } (({ let mut v57: &'static str = (match a0 { E::A(v29) => (if ((6usize) < (2usize)) { let v32: D = v29; if true { return 6u8; } "x" } else { for v33 in 0..2u8 { if false { for v34 in 0..2u8 { show!(1);
if false { break }     if let Some(v35) = Some(P { a: D(2), b: 2, c: D(12) }) { let _ = None::<u8>;
    let v37 = |v36: u8| { let v39 = |v38: u8| { false }; let _ = v39(7u8); let _ = v39(4); for v40 in 0..3u8 { let v41: bool = true;
if true { continue }     let v42: Option<(usize, E)> = None::<(usize, E)>; } 5 }; let _ = v37(6u8); let _ = v37(7); } }
    let v43: P = P { a: D(0), b: 0, c: D(10) }; }
if true { continue }     if true { let mut v44: usize = 1usize;
    if let Some(v45) = Some(3u8) { show!(true);
    if let Some(v46) = Some(1) { let v48 = |v47: u8| { let _ = Some(D(4)); None::<usize> }; let _ = v48(2u8); let _ = v48(3);
    let mut v49: P = P { a: D(3), b: 3, c: D(13) }; } } } else {  } } if let Some(v50) = Some((D(8), P { a: D(6), b: 6, c: D(16) })) { if false { let mut v51: bool = false;
    for v52 in 0..4u8 { let mut v53: &'static str = "";
    for v54 in 0..3u8 { show!(v52);
    let _ = D(3); } } } else { show!(2u8); }
    let v56 = |v55: u8| { true }; let _ = v56(4u8); let _ = v56(6); } "yy" }), E::B(v30, v31) if v31 => "yy", _ => "yy" }); true }) && false) }));
    7u8
}
fn f5(a0: u8, a1: &'static str) -> Option<u8> {
    let mut v65: (bool, (bool, bool)) = ({ if false { return (Some(None::<u8>))?; } let v64: (D, usize) = (match Some(D(4u8)) { Some(v63) => (D(8), 7usize), None => (D(8), 0usize) }); (false, (true, false)) });
    Some(1u8)
}
fn main() {
    show!("f0"); let _ = f0((match E::A(D(6)) { E::A(v9) => true, E::B(v10, v11) if v11 => v11, _ => true }), 3u8);
    show!("f0"); let _ = f0(((5u8) < (0u8)), 4u8);
    show!("f0"); let _ = f0((if true { false } else { let _ = D(8); let mut v12: usize = 8usize; true }), 2u8);
    show!("f0"); let _ = f0(!true, (if true { show!(3usize); 5u8 } else { let mut v13: E = E::C; 2u8 }));
    show!("f1"); let _ = f1(({ let mut v23: Vec<D> = Vec::new(); v23.push(D(5)); v23 }));
    show!("f1"); let _ = f1(({ let mut v24: Vec<D> = Vec::new(); v24.push(D(0)); v24 }));
    show!("f1"); let _ = f1(({ let mut v25: Vec<D> = Vec::new(); v25.push(D(3)); v25 }));
    show!("f1"); let _ = f1((if false { if false { show!(6u8);
    let mut v26: E = E::A(D(0)); } else { show!(3u8); } let v28 = |v27: u8| { D(5) }; let _ = v28(1u8); let _ = v28(3); Vec::<D>::new() } else { Vec::<D>::new() }));
    show!("f2"); let _ = f2(((8usize) * 0usize % 20), pick(false, (D(0), D(8)), (D(6), D(4))));
    show!("f2"); let _ = f2(((1usize) * 3usize % 20), (D(3), D(8)));
    show!("f2"); let _ = f2(8usize, pick(true, (D(8), D(2)), (D(6), D(3))));
    show!("f2"); let _ = f2(("yy").len(), (D(2), D(0)));
    show!("f3"); let _ = f3(p(""), D(2u8), 0);
    show!("f3"); let _ = f3(p("yy"), D(3u8), 4);
    show!("f3"); let _ = f3((if false { let _ = Some(0u8); let _ = D(6); "yy" } else { "yy" }), D(0), 4);
    show!("f3"); let _ = f3(p(""), D(0u8), 4);
    show!("f4"); let _ = f4((match E::B(1, false) { E::A(v58) => E::B(7, true), E::B(v59, v60) if v60 => E::C, _ => E::C }), D(2));
    show!("f4"); let _ = f4(E::B(6u8, false), D(7));
    show!("f4"); let _ = f4(E::B(7u8, false), D(1));
    show!("f4"); let _ = f4((if false { let mut v61: bool = true; E::A(D(0)) } else { let mut v62: D = D(2); E::A(D(0)) }), D(4));
    show!("f5"); let _ = f5(pick(false, 4u8, 1u8), "yy");
    show!("f5"); let _ = f5((match None::<bool> { Some(v66) => 0u8, None => 4u8 }), "");
    show!("f5"); let _ = f5(({ let _ = P { a: D(0), b: 0, c: D(10) }; show!(6); 3u8 }), "x");
    show!("f5"); let _ = f5(p(7u8), p("x"));
}

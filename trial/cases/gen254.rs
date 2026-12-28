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
fn f0(a0: (u8, P), a1: (i32, D)) -> Option<&'static str> {
    let v1: usize = 4usize;
    let mut v7: Option<(D, u8)> = once(|| Some((if true { show!((((2u8) * 2u8 % 20) as usize)); let mut v2: &'static str = p(""); (D(6), 3u8) } else { let mut v6: i32 = pick(({ (if false { let _ = mk(((0 * 5 % 20) as u8)); true } else { true }) }), once(|| ((3u8) as i32)), ((pick(true, 2, 2) + (match E::C { E::A(v3) => 7, E::B(v4, v5) if v5 => 0, _ => 1 })) % 60)); (D(4), 6u8) })));
    let _ = D(1u8);
    let mut v9: u8 = (match (Some(Some(2)))? { Some(v8) => (((D(6)).eat()) * 6u8 % 20), None => 5u8 });
    for v10 in 0..2u8 { let mut v17: Vec<Vec<u8>> = ({ let mut v11: Vec<Vec<u8>> = Vec::new(); v11.push(({ for v12 in 0..2u8 { for v13 in 0..2u8 { let mut v14: i32 = 6;
if false { continue }     v7 = None::<(D, u8)>; }
if true { continue }     let mut v15: Vec<(D, P)> = Vec::<(D, P)>::new(); } let mut v16: Vec<(E, D)> = Vec::<(E, D)>::new(); Vec::<u8>::new() })); v11 });
    let v18: E = E::B(7, true); }
    None::<&'static str>
}
fn f1(a0: Vec<&'static str>) -> u8 {
    let mut v39: E = pick(!(false && true), E::A((match E::B(7, true) { E::A(v25) => v25, E::B(v26, v27) if v27 => D(4), _ => D(2) })), (if (match E::A(D(3)) { E::A(v28) => true, E::B(v29, v30) if v30 => false, _ => true }) { if let Some(v31) = None::<(u8, usize)> { let v32: D = D(0); } if let Some(v33) = None::<u8> { let v35 = |v34: u8| { for v36 in 0..4u8 { let mut v37: (i32, bool) = (5, false);
    let v38: E = E::B(4, false); } 7u8 }; let _ = v35(6u8); let _ = v35(1); } E::B(4, false) } else { E::C }));
    1u8
}
fn f2(a0: P, a1: E) -> (i32, &'static str) {
    (p(7), "yy")
}
fn f3(a0: (usize, usize), a1: (bool, &'static str)) -> D {
    if app(|_| false, 3u8) { return D(1u8); }
    if app(|_| !true, 4u8) { for v44 in 0..3u8 { let mut v45: Vec<(E, i32)> = Vec::<(E, i32)>::new();
    let _ = Vec::<E>::new(); }
    let v46: u8 = 2u8; } else { let v47: usize = 3usize; }
    D(4)
}
fn f4(a0: u8) -> usize {
    for v49 in 0..2u8 { let _ = pick((({ let _ = Some(P { a: D(3), b: 3, c: D(13) }); for v50 in 0..3u8 { show!(1u8);
if false { continue }     let _ = E::A(D(0)); } false }) && false), Some(P { a: D(4), b: 4, c: D(14) }), None::<P>);
    let mut v51: E = E::B(4, false); }
    4usize
}
fn f5(a0: (i32, P), a1: bool, a2: Option<u8>) -> Vec<u8> {
    let _ = a2;
    let mut v53: i32 = pick(!a1, ({ let v52: P = P { a: D(1), b: 1, c: D(11) }; 0 }), 5);
    Vec::<u8>::new()
}
fn main() {
    show!("f0"); let _ = f0((match E::B(4, false) { E::A(v19) => (8u8, P { a: D(1), b: 1, c: D(11) }), E::B(v20, v21) if v21 => (5u8, P { a: D(5), b: 5, c: D(15) }), _ => (0u8, P { a: D(3), b: 3, c: D(13) }) }), (6, D(3)));
    show!("f0"); let _ = f0((0u8, P { a: D(0), b: 0, c: D(10) }), (2, D(8)));
    show!("f0"); let _ = f0(pick(true, (2u8, P { a: D(6), b: 6, c: D(16) }), (6u8, P { a: D(2), b: 2, c: D(12) })), (5, D(4)));
    show!("f0"); let _ = f0((1u8, P { a: D(6), b: 6, c: D(16) }), (match E::B(4, false) { E::A(v22) => (0, D(0)), E::B(v23, v24) if v24 => (8, D(7)), _ => (3, D(1)) }));
    show!("f1"); let _ = f1((match Some(None::<D>) { Some(v40) => Vec::<&'static str>::new(), None => Vec::<&'static str>::new() }));
    show!("f1"); let _ = f1(({ let mut v41: Vec<&'static str> = Vec::new(); v41.push("x"); v41 }));
    show!("f1"); let _ = f1((match Some(Vec::<E>::new()) { Some(v42) => Vec::<&'static str>::new(), None => Vec::<&'static str>::new() }));
    show!("f1"); let _ = f1((match Some(D(8)) { Some(v43) => Vec::<&'static str>::new(), None => Vec::<&'static str>::new() }));
    show!("f2"); let _ = f2(P { c: D(2), b: 4u8, a: D(3) }, E::A(D(0)));
    show!("f2"); let _ = f2(P { c: D(3), b: 2u8, a: D(0) }, E::C);
    show!("f2"); let _ = f2(P { a: D(7), b: 7, c: D(17) }, E::A(D(7)));
    show!("f2"); let _ = f2(P { c: D(6), b: 6u8, a: D(6) }, E::A(D(3)));
    show!("f3"); let _ = f3((4usize, 0usize), (true, "x"));
    show!("f3"); let _ = f3(({ (3usize, 7usize) }), (true, "x"));
    show!("f3"); let _ = f3(({ for v48 in 0..3u8 { if false { continue }     let _ = Vec::<E>::new(); } (2usize, 8usize) }), (false, ""));
    show!("f3"); let _ = f3((3usize, 3usize), (true, "yy"));
    show!("f4"); let _ = f4(((1u8) * 7u8 % 20));
    show!("f4"); let _ = f4(((8u8 + 7u8) % 60));
    show!("f4"); let _ = f4(once(|| 1u8));
    show!("f4"); let _ = f4(pick(true, 5u8, 0u8));
    show!("f5"); let _ = f5((match Some(5u8) { Some(v54) => (1, P { a: D(6), b: 6, c: D(16) }), None => (2, P { a: D(1), b: 1, c: D(11) }) }), false, None::<u8>);
    show!("f5"); let _ = f5((5, P { a: D(6), b: 6, c: D(16) }), true, None::<u8>);
    show!("f5"); let _ = f5(({ (2, P { a: D(5), b: 5, c: D(15) }) }), app(|_| true, 0u8), None::<u8>);
    show!("f5"); let _ = f5((match E::A(D(6)) { E::A(v55) => (6, P { a: D(7), b: 7, c: D(17) }), E::B(v56, v57) if v57 => (7, P { a: D(4), b: 4, c: D(14) }), _ => (7, P { a: D(8), b: 8, c: D(18) }) }), true, None::<u8>);
}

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
fn f0() -> Option<i32> {
    (if (Some(true))? { if true { return Some(0); } for v1 in 0..2u8 { let mut v2: P = P { a: D(4), b: 4, c: D(14) };
if false { continue }     let mut v3: (E, bool) = (E::C, false); } None::<i32> } else { Some(8) })
}
fn f1(a0: i32, a1: P, a2: E) -> D {
    let _ = D(3u8);
    let _ = (match (if ((2usize) == (3usize)) { if false { if true { return D(6); } } else {  } Some(D(1)) } else { let mut v4: (&'static str, bool) = ("x", false); v4 = ("x", false); None::<D> }) { Some(v5) => Vec::<bool>::new(), None => Vec::<bool>::new() });
    D(8)
}
fn f2(a0: &'static str, a1: Vec<&'static str>, a2: (D, u8)) -> Option<u8> {
    let mut v16: D = f1((match E::C { E::A(v10) => ((6usize) as i32), E::B(v11, v12) if v12 => (match E::A(D(6)) { E::A(v13) => 1, E::B(v14, v15) if v15 => 1, _ => 1 }), _ => 1 }), P { a: D(7), b: 7, c: D(17) }, E::A(D(6)));
    Some(6u8)
}
fn f3(a0: P, a1: E) -> u8 {
    (((4usize + 5usize) % 60) as u8)
}
fn f4(a0: (D, D), a1: usize) -> Option<E> {
    let v26: usize = p(a1);
    let _ = E::A(once(|| mk(6u8)));
    let v30: (u8, D) = ((((3u8) as i32) as u8), D((match E::A(D(3)) { E::A(v27) => 5u8, E::B(v28, v29) if v29 => 6u8, _ => 4u8 })));
    if (true || false) { return (match None::<D> { Some(v31) => None::<E>, None => Some(E::A(D(3))) }); }
    let v32: &'static str = p("yy");
    let _ = ({ P { c: D(6u8), b: ((8u8 + 5u8) % 60), a: mk(7u8) } });
    let v36: Vec<&'static str> = (match pick(true, E::C, E::C) { E::A(v33) => once(|| None::<Vec<&'static str>>), E::B(v34, v35) if v35 => (if true { None::<Vec<&'static str>> } else { Some(Vec::<&'static str>::new()) }), _ => Some(Vec::<&'static str>::new()) })?;
    Some(E::C)
}
fn f5(a0: E, a1: u8) -> D {
    let mut v37: u8 = a1;
    if ((0u8) == a1) { return ({ D(8) }); }
    let _ = (match Some("yy") { Some(v38) => Vec::<u8>::new(), None => Vec::<u8>::new() });
    for v39 in 0..3u8 { let v52: bool = (({ show!((match once(|| Some(Some("yy"))) { Some(v40) => ((("yy").len()) as i32), None => (if (if false { false } else { let mut v50: bool = ((({ show!((if ((match E::C { E::A(v41) => 8usize, E::B(v42, v43) if v43 => 5usize, _ => 8usize }) == (once(|| 0usize))) { v37 = (v37 + (2 as u8)) % 50; if !(if true { true } else { false }) { let v44: &'static str = p("yy");
    let mut v45: (Vec<u8>, E) = (Vec::<u8>::new(), E::A(D(0))); } else { let v46: bool = false; } 3 } else { if let Some(v47) = Some(true) { v37 = (v37 + v37) % 50;
    let mut v48: i32 = 4; } let v49: Option<P> = Some(P { a: D(1), b: 1, c: D(11) }); 7 })); true }) || false) && false); v37 = (v37 + v37) % 50; false }) { show!("x"); 1 } else { v37 = 7u8; 5 }) })); let mut v51: i32 = 2; 1usize }) == (4usize));
    for v53 in 0..3u8 { let v54: u8 = 8u8;
    show!(5usize); } }
    D(3)
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((match E::C { E::A(v6) => 5, E::B(v7, v8) if v8 => 6, _ => 8 }), P { a: D(6), b: 6, c: D(16) }, E::C);
    show!("f1"); let _ = f1(((3usize) as i32), P { a: D(7), b: 7, c: D(17) }, E::C);
    show!("f1"); let _ = f1((match Some(D(1)) { Some(v9) => 1, None => 7 }), P { a: D(8), b: 8, c: D(18) }, E::C);
    show!("f1"); let _ = f1(8, P { c: D(7), b: 6u8, a: D(6) }, E::A(D(3)));
    show!("f2"); let _ = f2("yy", (if true { let _ = D(3); Vec::<&'static str>::new() } else { show!(3u8); Vec::<&'static str>::new() }), (D(2), 5u8));
    show!("f2"); let _ = f2((if true { if true { let _ = P { a: D(5), b: 5, c: D(15) };
    let v17: bool = true; } let v19 = |v18: u8| { let v20: Vec<usize> = Vec::<usize>::new(); None::<D> }; let _ = v19(3u8); let _ = v19(6); "" } else { let mut v21: bool = true; "yy" }), Vec::<&'static str>::new(), (D(6), 6u8));
    show!("f2"); let _ = f2(p("x"), pick(false, Vec::<&'static str>::new(), Vec::<&'static str>::new()), (D(0), 6u8));
    show!("f2"); let _ = f2(p("x"), ({ let mut v22: Vec<&'static str> = Vec::new(); v22.push("yy"); v22 }), (D(2), 5u8));
    show!("f3"); let _ = f3(P { c: D(2), b: 7u8, a: D(8) }, E::B(7, true));
    show!("f3"); let _ = f3((match Some((D(3), D(0))) { Some(v23) => P { a: D(2), b: 2, c: D(12) }, None => P { a: D(7), b: 7, c: D(17) } }), E::B(4, false));
    show!("f3"); let _ = f3((if true { let mut v24: &'static str = "yy"; let _ = E::C; P { a: D(4), b: 4, c: D(14) } } else { show!(3u8); let mut v25: u8 = 5u8; P { a: D(6), b: 6, c: D(16) } }), E::B(7, true));
    show!("f3"); let _ = f3((if false { if false { show!(4u8);
    show!(7u8); } else { let _ = D(2); } P { a: D(1), b: 1, c: D(11) } } else { let _ = D(5); P { a: D(3), b: 3, c: D(13) } }), E::A(D(6)));
    show!("f4"); let _ = f4((D(0), D(0)), 1usize);
    show!("f4"); let _ = f4(once(|| (D(4), D(3))), 2usize);
    show!("f4"); let _ = f4(pick(true, (D(3), D(2)), (D(8), D(3))), 3usize);
    show!("f4"); let _ = f4((D(5), D(4)), 3usize);
    show!("f5"); let _ = f5((match E::B(4, false) { E::A(v55) => E::C, E::B(v56, v57) if v57 => E::C, _ => E::A(D(3)) }), 6u8);
    show!("f5"); let _ = f5(pick(true, E::C, E::B(7, true)), 0u8);
    show!("f5"); let _ = f5(E::B(7u8, false), 7u8);
    show!("f5"); let _ = f5((if true { E::B(7, true) } else { let mut v58: Option<u8> = None::<u8>; E::B(4, false) }), 2u8);
}

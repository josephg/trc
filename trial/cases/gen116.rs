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
fn f0(a0: bool, a1: u8) -> (P, usize) {
    if let Some(v1) = once(|| Some(D(1))) { let v2: bool = false; }
    (P { a: D(5), b: 5, c: D(15) }, 7usize)
}
fn f1(a0: u8) -> u8 {
    for v3 in 0..2u8 { show!(v3);
if false { break } }
    a0
}
fn f2(a0: u8) -> usize {
    ((("yy").len() + 8usize) % 60)
}
fn f3() -> usize {
    if ((match E::C { E::A(v9) => true, E::B(v10, v11) if v11 => v11, _ => false }) || false) { if ((f1(3u8)) < ((D(6)).eat())) { let _ = pick(({ show!((app(|_| P { c: D(6), b: 4u8, a: D(5) }, 4u8)).b); !false }), app(|_| E::A(D(4)), 8u8), E::A((P { a: D(2), b: 2, c: D(12) }).c));
    let mut v20: P = (match Some((E::C, P { a: D(8), b: 8, c: D(18) })) { Some(v12) => (if (match None::<D> { Some(v13) => true, None => true }) { if let Some(v17) = pick((if true { true } else { let mut v14: &'static str = p(""); let mut v15: (usize, P) = (5usize, P { a: D(6), b: 6, c: D(16) }); false }), Some(None::<usize>), (None::<u8>).map(|v16| Some(3usize))) { let v19 = |v18: u8| { 3 }; let _ = v19(5u8); let _ = v19(6);
    show!((p("yy")).len()); } P { c: D(0), b: 2u8, a: D(2) } } else { P { a: D(2), b: 2, c: D(12) } }), None => P { a: D(8), b: 8, c: D(18) } }); } } else { if let Some(v21) = None::<(D, bool)> { show!(1u8); } }
    5usize
}
fn f4(a0: D) -> i32 {
    app(|_| ((3u8) as i32), 7u8)
}
fn f5() -> Vec<i32> {
    if let Some(v33) = (Some(7u8)).map(|v29| (match E::C { E::A(v30) => false, E::B(v31, v32) if v32 => true, _ => true })) { let v34: i32 = 8;
    let mut v35: &'static str = p("yy"); }
    let v60: (Vec<&'static str>, (E, P)) = (if ((true || false) && (match Some(D(3)) { Some(v36) => false, None => true })) { let v53: &'static str = (match E::B(f1(8u8), ((7u8) < (7u8))) { E::A(v37) => app(|_| "", 8u8), E::B(v38, v39) if v39 => ({ let _ = (((None::<u8>).map(|v42| v42)).map(|v41| (P { a: D(2), b: 2, c: D(12) }).b)).map(|v40| ({ show!((if ((once(|| 5usize)) < (v38 as usize)) { let _ = mk(v38); (if ((4usize) == (1usize)) { (match E::B(1, false) { E::A(v43) => 3usize, E::B(v44, v45) if v45 => 7usize, _ => 0usize }) } else { f2(6u8) }) } else { let mut v46: usize = 8usize; if v39 { let v47: u8 = 2u8;
    let mut v48: i32 = 1; } else { let v49: u8 = 6u8; } 6usize })); if true { let v50: Option<u8> = None::<u8>;
    let mut v51: P = P { a: D(7), b: 7, c: D(17) }; } 2u8 })); let mut v52: P = P { a: D(2), b: 2, c: D(12) }; "x" }), _ => "x" }); let mut v54: u8 = 5u8; (Vec::<&'static str>::new(), (E::B(4, false), P { a: D(5), b: 5, c: D(15) })) } else { let mut v55: Vec<D> = Vec::<D>::new(); if true { if let Some(v56) = Some(2usize) { v55 = v55;
    let mut v57: u8 = 5u8; }
    let v58: (bool, usize) = (true, 2usize); } else { let v59: usize = 7usize; } (Vec::<&'static str>::new(), (E::A(D(0)), P { a: D(8), b: 8, c: D(18) })) });
    Vec::<i32>::new()
}
fn main() {
    show!("f0"); let _ = f0((6 < 5), 4u8);
    show!("f0"); let _ = f0(((8u8) < (5u8)), 7u8);
    show!("f0"); let _ = f0((true && false), 4u8);
    show!("f0"); let _ = f0(!true, (P { a: D(6), b: 6, c: D(16) }).b);
    show!("f1"); let _ = f1(risk(6u8));
    show!("f1"); let _ = f1((match None::<D> { Some(v4) => 5u8, None => 4u8 }));
    show!("f1"); let _ = f1((match E::C { E::A(v5) => 2u8, E::B(v6, v7) if v7 => v6, _ => 5u8 }));
    show!("f1"); let _ = f1((match Some(true) { Some(v8) => 2u8, None => 4u8 }));
    show!("f2"); let _ = f2(((4u8 + 7u8) % 60));
    show!("f2"); let _ = f2((4 as u8));
    show!("f2"); let _ = f2(p(1u8));
    show!("f2"); let _ = f2(risk(0u8));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4((match None::<u8> { Some(v22) => D(3), None => D(3) }));
    show!("f4"); let _ = f4((match E::C { E::A(v23) => D(5), E::B(v24, v25) if v25 => D(6), _ => D(4) }));
    show!("f4"); let _ = f4(D(1u8));
    show!("f4"); let _ = f4(({ let v26: u8 = 5u8; for v27 in 0..2u8 { let _ = Some(3);
    let v28: u8 = 5u8; } D(5) }));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

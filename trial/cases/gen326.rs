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
fn f0() -> usize {
    if pick((if true { for v1 in 0..2u8 { let mut v2: bool = false;
    let _ = D(8); } show!(false); false } else { let mut v3: ((i32, &'static str), u8) = ((4, "yy"), 8u8); if true { return 2usize; } true }), true, true) {  }
    7usize
}
fn f1(a0: bool, a1: i32, a2: P) -> bool {
    once(|| (8 == 4))
}
fn f2(a0: D, a1: &'static str) -> P {
    let _ = ({ let mut v10: Vec<D> = Vec::new(); v10.push(a0); v10 });
    (match (if true { let mut v11: Option<E> = Some(E::C); E::A(D(3)) } else { let mut v12: D = D(6); E::C }) { E::A(v13) => P { a: D(2), b: 2, c: D(12) }, E::B(v14, v15) if v15 => P { a: D(6), b: 6, c: D(16) }, _ => P { a: D(3), b: 3, c: D(13) } })
}
fn f3(a0: D, a1: &'static str, a2: Option<u8>) -> D {
    let v23: (u8, (E, D)) = (match (match Some(7) { Some(v16) => a2.map(|v17| Some(1)), None => ({ let v18: D = a0; Some(Some(2)) }) }) { Some(v19) => (({ 5u8 }), (match E::B(4, false) { E::A(v20) => (E::C, D(6)), E::B(v21, v22) if v22 => (E::A(D(0)), D(7)), _ => (E::B(4, false), D(7)) })), None => (risk(3u8), pick(true, (E::C, D(6)), (E::B(4, false), D(3)))) });
    let v37: i32 = ({ let v25 = |v24: u8| { let _ = (match Some(pick(true, D(5), D(7))) { Some(v26) => (match E::A(D(8)) { E::A(v27) => pick(true, Vec::<u8>::new(), Vec::<u8>::new()), E::B(v28, v29) if v29 => pick(false, Vec::<u8>::new(), Vec::<u8>::new()), _ => Vec::<u8>::new() }), None => ({ let mut v30: Vec<u8> = Vec::new(); v30.push(p(7u8)); v30 }) }); let _ = mk(v24); ({ D(v24) }) }; let _ = v25(7u8); let _ = v25(6); if !((7usize) < (7usize)) { let mut v31: D = D(pick((5 < 4), ((2u8 + 1u8) % 60), pick(true, 5u8, 4u8)));
    let _ = (if (match (Some(2u8)).map(|v32| (true, 0u8)) { Some(v33) => (match E::A(D(0)) { E::A(v34) => false, E::B(v35, v36) if v36 => false, _ => true }), None => ((4usize) < (7usize)) }) { ({ v31 = v31; Vec::<u8>::new() }) } else { Vec::<u8>::new() }); } else { show!(false); } 8 });
    D(7)
}
fn f4(a0: i32, a1: bool) -> E {
    let v43: D = D((if a1 { 1u8 } else { 5u8 }));
    E::C
}
fn f5(a0: Vec<&'static str>, a1: i32) -> E {
    let v44: &'static str = p("x");
    let _ = (match Some((if false { E::B(4, false) } else { for v45 in 0..4u8 { let v46: usize = 4usize;
    let mut v47: D = D(4); } let v48: Vec<u8> = Vec::<u8>::new(); E::C })) { Some(v49) => Vec::<D>::new(), None => Vec::<D>::new() });
    E::A(D(3))
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((match E::A(D(6)) { E::A(v4) => true, E::B(v5, v6) if v6 => v6, _ => false }), 7, P { a: D(0), b: 0, c: D(10) });
    show!("f1"); let _ = f1((match E::C { E::A(v7) => false, E::B(v8, v9) if v9 => v9, _ => false }), 2, P { a: D(4), b: 4, c: D(14) });
    show!("f1"); let _ = f1(false, ((6usize) as i32), P { a: D(6), b: 6, c: D(16) });
    show!("f1"); let _ = f1(((0u8) < (1u8)), 8, P { a: D(3), b: 3, c: D(13) });
    show!("f2"); let _ = f2(D(6u8), "x");
    show!("f2"); let _ = f2(mk(8u8), pick(false, "", "yy"));
    show!("f2"); let _ = f2(mk(5u8), p("yy"));
    show!("f2"); let _ = f2(D(0u8), p(""));
    show!("f3"); let _ = f3(once(|| D(4)), p("x"), Some(7u8));
    show!("f3"); let _ = f3(({ let v39 = |v38: u8| { (6usize, D(1)) }; let _ = v39(8u8); let _ = v39(7); let _ = E::A(D(0)); D(2) }), "", Some(6u8));
    show!("f3"); let _ = f3((match E::C { E::A(v40) => D(3), E::B(v41, v42) if v42 => D(4), _ => D(6) }), "x", Some(7u8));
    show!("f3"); let _ = f3(D(0), "", Some(2u8));
    show!("f4"); let _ = f4((5 * 4 % 20), ((0usize) == (0usize)));
    show!("f4"); let _ = f4(((7 + 2) % 60), true);
    show!("f4"); let _ = f4(((6 + 2) % 60), false);
    show!("f4"); let _ = f4(((3 + 5) % 60), false);
    show!("f5"); let _ = f5(({ let mut v50: Vec<&'static str> = Vec::new(); v50.push(""); v50 }), ((1 + 7) % 60));
    show!("f5"); let _ = f5(({ let mut v51: Vec<&'static str> = Vec::new(); v51.push("yy"); v51 }), ({ let mut v52: &'static str = "yy"; 2 }));
    show!("f5"); let _ = f5((match E::C { E::A(v53) => Vec::<&'static str>::new(), E::B(v54, v55) if v55 => Vec::<&'static str>::new(), _ => Vec::<&'static str>::new() }), 1);
    show!("f5"); let _ = f5(pick(false, Vec::<&'static str>::new(), Vec::<&'static str>::new()), 5);
}

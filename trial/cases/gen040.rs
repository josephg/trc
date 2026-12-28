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
fn f0(a0: D, a1: usize, a2: Option<i32>) -> D {
    let mut v1: D = a0;
    let v6: Vec<usize> = (match Some(once(|| E::B(7, true))) { Some(v2) => ({ let mut v3: Vec<usize> = Vec::new(); v3.push((match Some(Vec::<D>::new()) { Some(v4) => a1, None => 5usize })); v3 }), None => once(|| ({ let mut v5: Vec<usize> = Vec::new(); v5.push(4usize); v5 })) });
    if ((!false) || (if false { false } else { true })) { v1 = (match ({ let mut v8: i32 = (match Some(Vec::<D>::new()) { Some(v7) => 3, None => 6 }); if false { show!(7u8);
    let _ = (8usize, D(2)); } else { if false { let v9: u8 = 8u8;
    let v10: D = D(5); } else { let v11: P = P { a: D(4), b: 4, c: D(14) }; } } Some(7u8) }) { Some(v12) => v1, None => D(6) });
    if let Some(v13) = Some(Vec::<u8>::new()) { let mut v14: u8 = 7u8;
    let _ = (E::B(7, true), 3u8); } } else { show!(7usize); }
    D(8)
}
fn f1(a0: u8, a1: i32, a2: i32) -> u8 {
    for v15 in 0..3u8 { let v16: u8 = v15;
    let _ = P { a: D(4), b: 4, c: D(14) }; }
    1u8
}
fn f2(a0: Vec<D>) -> Option<usize> {
    let mut v27: u8 = 4u8;
    let mut v35: Vec<E> = (if (if (true && false) { (match E::A(D(0)) { E::A(v28) => true, E::B(v29, v30) if v30 => true, _ => false }) } else { (match E::C { E::A(v31) => false, E::B(v32, v33) if v33 => true, _ => false }) }) { Vec::<E>::new() } else { let mut v34: u8 = v27; Vec::<E>::new() });
    Some(2usize)
}
fn f3(a0: D, a1: usize) -> Vec<u8> {
    ({ let mut v39: Vec<u8> = Vec::new(); v39.push((if false { let mut v40: usize = 2usize; let v41: bool = true; 5u8 } else { 1u8 })); v39 })
}
fn f4() -> P {
    let v51: u8 = (if once(|| (match E::A(D(3)) { E::A(v47) => true, E::B(v48, v49) if v49 => true, _ => true })) { 0u8 } else { show!(false); let v50: Option<i32> = Some(5); 3u8 });
    P { a: D(4), b: 4, c: D(14) }
}
fn f5(a0: &'static str) -> E {
    let mut v58: bool = ((7 < 7) || (match E::A(D(8)) { E::A(v52) => (match E::C { E::A(v55) => true, E::B(v56, v57) if v57 => true, _ => true }), E::B(v53, v54) if v54 => v54, _ => false }));
    if !(match None::<bool> { Some(v59) => v59, None => v58 }) { if pick(v58, v58, false) { for v60 in 0..3u8 { v58 = (((6u8) < (5u8)) || v58);
    if v58 { if v58 { v58 = v58;
    let v62 = |v61: u8| { (v58 && (if false { v58 } else { show!(v61); v58 })) }; let _ = v62(6u8); let _ = v62(7); }
    let _ = f0(({ if let Some(v63) = ({ Some(Some(D(4))) }) { if let Some(v66) = (if true { let v65: D = (if v58 { let v64: &'static str = ""; D(2) } else { let _ = D(7); D(7) }); show!(8u8); None::<E> } else { Some(E::C) }) { for v67 in 0..2u8 { let mut v68: Option<Vec<D>> = Some(Vec::<D>::new());
if true { break }     let v69: D = D(7); }
    show!(a0); }
    let mut v70: Option<i32> = None::<i32>; } D(0) }), 8usize, Some(4)); } else { v58 = true; } }
    let v71: Vec<D> = Vec::<D>::new(); }
    let mut v72: E = E::C; } else { v58 = false; }
    E::A(D(3))
}
fn main() {
    show!("f0"); let _ = f0(D(6u8), ((0usize + 3usize) % 60), Some(6));
    show!("f0"); let _ = f0(D(0u8), ({ 5usize }), Some(2));
    show!("f0"); let _ = f0(({ let _ = P { a: D(2), b: 2, c: D(12) }; D(6) }), 8usize, Some(3));
    show!("f0"); let _ = f0(pick(true, D(5), D(2)), 2usize, None::<i32>);
    show!("f1"); let _ = f1(((4u8) * 7u8 % 20), (if true { 8 } else { if true { if true { let v18 = |v17: u8| { P { a: D(2), b: 2, c: D(12) } }; let _ = v18(3u8); let _ = v18(8);
    let _ = E::C; } else { let mut v19: i32 = 5; }
    let v21 = |v20: u8| { (true, true) }; let _ = v21(1u8); let _ = v21(6); } else { let v23 = |v22: u8| { show!(0usize); P { a: D(6), b: 6, c: D(16) } }; let _ = v23(5u8); let _ = v23(3); } 6 }), 4);
    show!("f1"); let _ = f1((P { a: D(5), b: 5, c: D(15) }).b, 3, 5);
    show!("f1"); let _ = f1((match E::B(7, true) { E::A(v24) => 4u8, E::B(v25, v26) if v26 => v25, _ => 8u8 }), 2, 8);
    show!("f1"); let _ = f1(p(6u8), ((5 + 6) % 60), 2);
    show!("f2"); let _ = f2(({ let mut v36: Vec<D> = Vec::new(); v36.push(D(8)); v36 }));
    show!("f2"); let _ = f2(({ let mut v37: Vec<D> = Vec::new(); v37.push(D(5)); v37 }));
    show!("f2"); let _ = f2(({ let mut v38: Vec<D> = Vec::new(); v38.push(D(7)); v38 }));
    show!("f2"); let _ = f2(Vec::<D>::new());
    show!("f3"); let _ = f3(({ if false { let _ = (D(1), 5u8);
    let mut v42: &'static str = ""; } else { show!(false); } if false { let v43: E = E::C; } else { show!("x"); } D(2) }), 3usize);
    show!("f3"); let _ = f3(D(5u8), 1usize);
    show!("f3"); let _ = f3((match E::B(1, false) { E::A(v44) => D(3), E::B(v45, v46) if v46 => D(5), _ => D(8) }), 6usize);
    show!("f3"); let _ = f3(mk(8u8), 2usize);
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(pick(true, "x", "x"));
    show!("f5"); let _ = f5(({ let mut v73: Vec<bool> = Vec::<bool>::new(); let v74: (D, i32) = (D(2), 0); "yy" }));
    show!("f5"); let _ = f5((match E::A(D(0)) { E::A(v75) => "", E::B(v76, v77) if v77 => "x", _ => "yy" }));
    show!("f5"); let _ = f5(p("x"));
}

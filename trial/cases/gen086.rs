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
fn f0(a0: Option<i32>) -> i32 {
    if ((2u8) < (6u8)) { return 5; }
    let mut v1: u8 = 3u8;
    v1 = v1;
    let mut v4: u8 = ({ let mut v3: Vec<Option<D>> = ({ let mut v2: Vec<Option<D>> = Vec::new(); v2.push(once(|| Some(D(2)))); v2 }); v1 });
    show!((((match E::A(D(8)) { E::A(v5) => (match Some(8u8) { Some(v8) => 3u8, None => v1 }), E::B(v6, v7) if v7 => (match None::<u8> { Some(v9) => 0u8, None => 0u8 }), _ => v1 }) + app(|_| ({ v4 }), 4u8)) % 60));
    v4 = ({ D(3) }).eat();
    let mut v16: &'static str = (match ({ let v11: Vec<E> = ({ let mut v10: Vec<E> = Vec::new(); v10.push(E::A(D(v4))); v10 }); for v12 in 0..2u8 { let v13: D = D(v12);
    v1 = once(|| v1); } None::<bool> }) { Some(v14) => (match Some(8usize) { Some(v15) => "x", None => "yy" }), None => "x" });
    ({ (v4 as i32) })
}
fn f1(a0: &'static str, a1: Vec<D>) -> Option<E> {
    let mut v18: D = D(1u8);
    let v23: P = P { c: D(((0u8) * 4u8 % 20)), b: ({ v18 = v18; (match E::A(D(0)) { E::A(v19) => 1u8, E::B(v20, v21) if v21 => v20, _ => 1u8 }) }), a: (if (false && false) { D(3) } else { (match Some(true) { Some(v22) => D(6), None => D(7) }) }) };
    let mut v25: ((D, D), (u8, u8)) = (({ if (match Some("") { Some(v24) => true, None => false }) { return Some(E::A(D(3))); } (D(6), D(1)) }), once(|| (3u8, 3u8)));
    v25 = v25;
    let v27 = |v26: u8| { v26 }; let _ = v27(5u8); let _ = v27(6);
    let mut v31: Vec<Vec<bool>> = (if true { Vec::<Vec<bool>>::new() } else { let v29 = |v28: u8| { v28 }; let _ = v29(4u8); let _ = v29(1); ({ let mut v30: Vec<Vec<bool>> = Vec::new(); v30.push(Vec::<bool>::new()); v30 }) });
    v31 = v31;
    let v33: bool = ({ (match Some(D(1)) { Some(v32) => true, None => false }) });
    pick((if false { let v35 = |v34: u8| { (2u8, E::A(D(3))) }; let _ = v35(6u8); let _ = v35(7); let _ = D(6); false } else { let v36: u8 = 6u8; v33 }), Some(E::B(7, true)), Some(E::B(7, true)))
}
fn f2(a0: u8) -> Option<&'static str> {
    let v38: &'static str = p("yy");
    if ((true || true) || true) { let mut v39: D = (Some(D(0)))?; } else { let mut v46: i32 = once(|| (match E::B(2u8, false) { E::A(v40) => once(|| 7), E::B(v41, v42) if v42 => pick(true, 5, 0), _ => (match E::C { E::A(v43) => 8, E::B(v44, v45) if v45 => 4, _ => 7 }) })); }
    show!(once(|| p(((1usize + 4usize) % 60))));
    let v48 = |v47: u8| { let _ = app(|_| (match E::C { E::A(v49) => ({ for v52 in 0..2u8 { show!(v38);
if false { break }     let mut v53: u8 = a0; } let _ = D(4); P { a: D(2), b: 2, c: D(12) } }), E::B(v50, v51) if v51 => P { a: D(5), b: 5, c: D(15) }, _ => P { a: D(1), b: 1, c: D(11) } }), 0u8); let _ = D(2); Vec::<E>::new() }; let _ = v48(3u8); let _ = v48(2);
    None::<&'static str>
}
fn f3(a0: u8, a1: u8) -> P {
    if pick(false, true, false) { return (match None::<&'static str> { Some(v57) => P { a: D(8), b: 8, c: D(18) }, None => P { a: D(5), b: 5, c: D(15) } }); }
    let v62: u8 = pick((match Some((4u8, D(8))) { Some(v58) => app(|_| true, 6u8), None => (match E::A(D(0)) { E::A(v59) => true, E::B(v60, v61) if v61 => v61, _ => true }) }), 0u8, 1u8);
    P { a: D(0), b: 0, c: D(10) }
}
fn f4() -> bool {
    let mut v69: D = D(risk((if true { let _ = (D(3), false); let v66: Option<bool> = None::<bool>; 8u8 } else { let v68 = |v67: u8| { if true { show!("x"); } show!(true); Vec::<bool>::new() }; let _ = v68(2u8); let _ = v68(4); 0u8 })));
    false
}
fn f5(a0: Option<E>) -> u8 {
    (match (if true { let mut v70: Vec<bool> = Vec::<bool>::new(); Some(P { a: D(5), b: 5, c: D(15) }) } else { let v72 = |v71: u8| { let _ = E::C; let v73: bool = false; (2u8, true) }; let _ = v72(8u8); let _ = v72(3); None::<P> }) { Some(v74) => 3u8, None => 3u8 })
}
fn main() {
    show!("f0"); let _ = f0(pick(true, None::<i32>, Some(3)));
    show!("f0"); let _ = f0(Some(5));
    show!("f0"); let _ = f0(once(|| Some(4)));
    show!("f0"); let _ = f0((None::<u8>).map(|v17| 6));
    show!("f1"); let _ = f1(p(""), ({ let mut v37: Vec<D> = Vec::new(); v37.push(D(0)); v37 }));
    show!("f1"); let _ = f1(p("x"), Vec::<D>::new());
    show!("f1"); let _ = f1("yy", pick(false, Vec::<D>::new(), Vec::<D>::new()));
    show!("f1"); let _ = f1(({ "yy" }), Vec::<D>::new());
    show!("f2"); let _ = f2((D(8)).eat());
    show!("f2"); let _ = f2((match E::A(D(3)) { E::A(v54) => 8u8, E::B(v55, v56) if v56 => 4u8, _ => 8u8 }));
    show!("f2"); let _ = f2(app(|_| 0u8, 2u8));
    show!("f2"); let _ = f2(((2u8) * 0u8 % 20));
    show!("f3"); let _ = f3(((3u8 + 6u8) % 60), 2u8);
    show!("f3"); let _ = f3((match E::C { E::A(v63) => 5u8, E::B(v64, v65) if v65 => v64, _ => 4u8 }), 1u8);
    show!("f3"); let _ = f3((P { a: D(4), b: 4, c: D(14) }).b, ((3u8 + 4u8) % 60));
    show!("f3"); let _ = f3(once(|| 6u8), ((1u8 + 8u8) % 60));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(pick(false, None::<E>, Some(E::A(D(0)))));
    show!("f5"); let _ = f5(pick(true, None::<E>, Some(E::C)));
    show!("f5"); let _ = f5(f1("", Vec::<D>::new()));
    show!("f5"); let _ = f5(({ for v75 in 0..2u8 { show!(7u8);
    let mut v76: P = P { a: D(3), b: 3, c: D(13) }; } Some(E::A(D(3))) }));
}

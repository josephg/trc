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
fn f0(a0: u8) -> D {
    for v1 in 0..4u8 { show!(({ let v3 = |v2: u8| { let mut v4: D = D(5); 6u8 }; let _ = v3(4u8); let _ = v3(6); 0usize }));
    let mut v5: Vec<Vec<u8>> = Vec::<Vec<u8>>::new(); }
    D(8)
}
fn f1(a0: E, a1: Vec<u8>) -> &'static str {
    let v8 = |v7: u8| { let v10 = |v9: u8| { ((0usize) == (6usize)) }; let _ = v10(3u8); let _ = v10(3); ((match E::C { E::A(v11) => D(3), E::B(v12, v13) if v13 => D(7), _ => D(2) }), risk(2u8)) }; let _ = v8(4u8); let _ = v8(7);
    let mut v23: (Vec<D>, (D, bool)) = (match Some(({ Some(P { a: D(8), b: 8, c: D(18) }) })) { Some(v14) => ({ let mut v21: u8 = once(|| (match E::A(D(2)) { E::A(v15) => (match E::A(D(3)) { E::A(v18) => 6u8, E::B(v19, v20) if v20 => 4u8, _ => 3u8 }), E::B(v16, v17) if v17 => v16, _ => app(|_| 0u8, 4u8) })); let _ = mk(v21); (Vec::<D>::new(), (D(7), false)) }), None => (({ let mut v22: Vec<D> = Vec::new(); v22.push(D(1)); v22 }), (if false { (D(8), true) } else { (D(6), false) })) });
    p("")
}
fn f2(a0: u8, a1: P) -> Option<u8> {
    if (match (if true { let mut v30: Option<E> = None::<E>; E::C } else { let mut v31: usize = 2usize; if false { let mut v32: Vec<Option<u8>> = Vec::<Option<u8>>::new();
    let mut v33: bool = false; } E::A(D(6)) }) { E::A(v34) => true, E::B(v35, v36) if v36 => v36, _ => true }) { let mut v37: u8 = 5u8;
    show!(2); } else { for v38 in 0..4u8 { if true { let mut v39: u8 = 3u8; } else { let v41 = |v40: u8| { true }; let _ = v41(5u8); let _ = v41(4); }
if true { break }     if true { let v42: Vec<E> = Vec::<E>::new(); } } }
    Some(8u8)
}
fn f3(a0: Vec<i32>, a1: &'static str) -> Vec<P> {
    show!((P { c: (match Some(5u8) { Some(v47) => D(2), None => D(4) }), b: ((3u8 + 4u8) % 60), a: D(2u8) }).b);
    let mut v49: P = ({ let v48: u8 = p(p(1u8)); let _ = D(8); P { a: D(4), b: 4, c: D(14) } });
    Vec::<P>::new()
}
fn f4() -> Vec<i32> {
    for v58 in 0..4u8 { show!(p((if once(|| true) { 3usize } else { 4usize })));
    let _ = E::A(D(6)); }
    Vec::<i32>::new()
}
fn f5(a0: Option<bool>) -> Vec<&'static str> {
    let _ = once(|| ({ let mut v59: Vec<E> = Vec::new(); v59.push(E::A(D(0))); v59 }));
    let mut v60: i32 = ({ p(1) });
    let v67: Vec<E> = ({ for v61 in 0..4u8 { for v62 in 0..3u8 { let mut v63: u8 = v62;
    let v65 = |v64: u8| { show!(v62); show!(v60); v64 }; let _ = v65(3u8); let _ = v65(8); }
if true { continue }     let v66: usize = 2usize; } Vec::<E>::new() });
    Vec::<&'static str>::new()
}
fn main() {
    show!("f0"); let _ = f0(size(D(5)));
    show!("f0"); let _ = f0(((7u8 + 1u8) % 60));
    show!("f0"); let _ = f0(size(D(3)));
    show!("f0"); let _ = f0((match Some("") { Some(v6) => 2u8, None => 0u8 }));
    show!("f1"); let _ = f1(E::B(1, false), ({ let v25 = |v24: u8| { let _ = D(2); 7u8 }; let _ = v25(5u8); let _ = v25(3); Vec::<u8>::new() }));
    show!("f1"); let _ = f1((match E::B(7, true) { E::A(v26) => E::C, E::B(v27, v28) if v28 => E::A(D(6)), _ => E::C }), Vec::<u8>::new());
    show!("f1"); let _ = f1(E::A(D(1)), (match Some(P { a: D(1), b: 1, c: D(11) }) { Some(v29) => Vec::<u8>::new(), None => Vec::<u8>::new() }));
    show!("f1"); let _ = f1(E::B(8u8, false), Vec::<u8>::new());
    show!("f2"); let _ = f2((Some(D(4))).more(), (match E::A(D(6)) { E::A(v43) => P { a: D(0), b: 0, c: D(10) }, E::B(v44, v45) if v45 => P { a: D(3), b: 3, c: D(13) }, _ => P { a: D(3), b: 3, c: D(13) } }));
    show!("f2"); let _ = f2(size(D(2)), P { a: D(6), b: 6, c: D(16) });
    show!("f2"); let _ = f2(once(|| 3u8), P { a: D(2), b: 2, c: D(12) });
    show!("f2"); let _ = f2((match None::<Option<E>> { Some(v46) => 6u8, None => 0u8 }), P { a: D(0), b: 0, c: D(10) });
    show!("f3"); let _ = f3(({ let mut v50: Vec<i32> = Vec::new(); v50.push(5); v50 }), p("yy"));
    show!("f3"); let _ = f3(({ let mut v51: Vec<i32> = Vec::new(); v51.push(5); v51 }), f1(E::B(4, false), Vec::<u8>::new()));
    show!("f3"); let _ = f3(({ let mut v52: Vec<i32> = Vec::new(); v52.push(3); v52 }), (if false { for v53 in 0..2u8 { let mut v54: (D, D) = (D(2), D(8));
    let v55: P = P { a: D(4), b: 4, c: D(14) }; } "x" } else { let mut v56: Vec<bool> = Vec::<bool>::new(); "" }));
    show!("f3"); let _ = f3(({ let mut v57: Vec<i32> = Vec::new(); v57.push(5); v57 }), ({ "yy" }));
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5((Some(2u8)).map(|v68| false));
    show!("f5"); let _ = f5((if false { let _ = (D(2), 0u8); Some(true) } else { for v69 in 0..4u8 { if false { show!(6u8); } } Some(false) }));
    show!("f5"); let _ = f5(once(|| None::<bool>));
    show!("f5"); let _ = f5(None::<bool>);
}

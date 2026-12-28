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
fn f0(a0: Option<E>, a1: Vec<usize>) -> Vec<usize> {
    if (false || false) { return Vec::<usize>::new(); }
    Vec::<usize>::new()
}
fn f1(a0: &'static str, a1: u8, a2: Vec<D>) -> Option<u8> {
    Some(a1)
}
fn f2(a0: Vec<u8>) -> (u8, usize) {
    if (((1u8) < (7u8)) || true) { let _ = (match E::B((match E::B(4, false) { E::A(v7) => 3u8, E::B(v8, v9) if v9 => 6u8, _ => 3u8 }), ((5u8) == (3u8))) { E::A(v10) => (E::C, E::A(D(2))), E::B(v11, v12) if v12 => (if app(|_| true, 5u8) { for v13 in 0..2u8 { let v15 = |v14: u8| { for v16 in 0..2u8 { let _ = (if ((0usize) == (match E::A(D(0)) { E::A(v17) => 7usize, E::B(v18, v19) if v19 => 8usize, _ => 5usize })) { D(2) } else { let v21 = |v20: u8| { 1usize }; let _ = v21(0u8); let _ = v21(0); D(1) });
if false { continue }     let _ = E::B(1, false); } (false, 1u8) }; let _ = v15(8u8); let _ = v15(5);
if false { continue }     let v22: E = E::B(1, false); } (E::C, E::C) } else { let v23: (D, u8) = (D(6), 6u8); show!(v11); (E::C, E::C) }), _ => (E::A(D(6)), E::C) });
    let mut v24: usize = 0usize; }
    (1u8, 8usize)
}
fn f3() -> D {
    if let Some(v52) = (if false { Some(Some(E::A(D(3)))) } else { if ({ let v34: ((E, bool), Vec<bool>) = (match (match None::<Option<usize>> { Some(v27) => Some(8u8), None => Some(1u8) }) { Some(v28) => ((match E::A(D(0)) { E::A(v29) => (E::A(D(0)), false), E::B(v30, v31) if v31 => (E::C, true), _ => (E::C, true) }), ({ let mut v32: Vec<bool> = Vec::new(); v32.push(true); v32 })), None => ((E::A(D(3)), false), ({ let mut v33: Vec<bool> = Vec::new(); v33.push(true); v33 })) }); if let Some(v48) = ({ let _ = (if (match E::B(8u8, true) { E::A(v35) => (match Some(7u8) { Some(v38) => true, None => false }), E::B(v36, v37) if v37 => !v37, _ => ({ let v40 = |v39: u8| { let _ = P { c: mk(((8u8 + v39) % 60)), b: v39, a: D(v39) }; ((match None::<Option<P>> { Some(v41) => 8, None => 8 }) as usize) }; let _ = v40(7u8); let _ = v40(3); false }) }) { let v45: P = ({ let mut v44: P = (match Some((if true { show!(0u8); Some(E::A(D(0))) } else { let v42: Vec<&'static str> = Vec::<&'static str>::new(); if false { show!(7usize); } Some(E::B(4, false)) })) { Some(v43) => P { a: D(4), b: 4, c: D(14) }, None => P { a: D(2), b: 2, c: D(12) } }); P { a: D(6), b: 6, c: D(16) } }); (false, D(4)) } else { let mut v46: E = E::A(D(3)); let v47: Option<bool> = Some(true); (true, D(6)) }); None::<i32> }) { if let Some(v49) = Some(Vec::<&'static str>::new()) { let _ = D(4);
    let v50: u8 = 1u8; }
    show!(true); } false }) { let mut v51: D = D(6); } Some(Some(E::C)) }) { show!(false);
    show!(0usize); }
    D(2)
}
fn f4() -> Vec<D> {
    ({ let mut v53: Vec<D> = Vec::new(); v53.push(pick(false, D(3), D(3))); v53 })
}
fn f5(a0: i32, a1: &'static str, a2: &'static str) -> D {
    ({ (P { a: D(2), b: 2, c: D(12) }).a })
}
fn main() {
    show!("f0"); let _ = f0(Some(E::B(4, false)), ({ let mut v1: Vec<usize> = Vec::new(); v1.push(5usize); v1 }));
    show!("f0"); let _ = f0(Some(E::B(1, false)), pick(true, Vec::<usize>::new(), Vec::<usize>::new()));
    show!("f0"); let _ = f0(pick(true, Some(E::A(D(0))), Some(E::A(D(3)))), Vec::<usize>::new());
    show!("f0"); let _ = f0(Some(E::B(1, false)), ({ let mut v2: Vec<usize> = Vec::new(); v2.push(0usize); v2 }));
    show!("f1"); let _ = f1(pick(true, "x", ""), 5u8, Vec::<D>::new());
    show!("f1"); let _ = f1(p("yy"), (match E::C { E::A(v3) => 0u8, E::B(v4, v5) if v5 => v4, _ => 0u8 }), Vec::<D>::new());
    show!("f1"); let _ = f1((match Some(D(2)) { Some(v6) => "yy", None => "x" }), 3u8, Vec::<D>::new());
    show!("f1"); let _ = f1(p("x"), pick(true, 3u8, 3u8), Vec::<D>::new());
    show!("f2"); let _ = f2((match Some(("", P { a: D(5), b: 5, c: D(15) })) { Some(v25) => Vec::<u8>::new(), None => Vec::<u8>::new() }));
    show!("f2"); let _ = f2(Vec::<u8>::new());
    show!("f2"); let _ = f2(Vec::<u8>::new());
    show!("f2"); let _ = f2((match Some(5u8) { Some(v26) => Vec::<u8>::new(), None => Vec::<u8>::new() }));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(7, "x", "yy");
    show!("f5"); let _ = f5(4, p("yy"), "");
    show!("f5"); let _ = f5((match E::C { E::A(v54) => 8, E::B(v55, v56) if v56 => 5, _ => 2 }), "", "yy");
    show!("f5"); let _ = f5(pick(false, 7, 5), "", "yy");
}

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
fn f0(a0: E) -> Option<usize> {
    let _ = mk(p(((1u8 + 1u8) % 60)));
    let v10: (D, &'static str) = (match (if pick(false, false, true) { let v1: D = mk((((None::<u8>)? + 2u8) % 60)); E::C } else { if let Some(v2) = Some(D(7)) { let v3: bool = true; } let v5 = |v4: u8| { let mut v6: Option<i32> = Some(5); show!("yy"); E::B(1, false) }; let _ = v5(1u8); let _ = v5(3); a0 }) { E::A(v7) => (D(4), "x"), E::B(v8, v9) if v9 => (D(4), "yy"), _ => (D(1), "x") });
    None::<usize>
}
fn f1(a0: Option<u8>, a1: Vec<D>) -> Option<&'static str> {
    if let Some(v11) = pick((4 == 5), Some(""), Some("")) { let mut v12: Option<D> = Some(D(2));
    v12 = v12; }
    Some("")
}
fn f2(a0: E, a1: i32) -> E {
    ({ E::B(0u8, true) })
}
fn f3(a0: Option<D>, a1: Vec<usize>) -> (&'static str, usize) {
    (if (match E::B(7, true) { E::A(v16) => false, E::B(v17, v18) if v18 => false, _ => true }) { ("", 8usize) } else { let _ = (5u8, 2u8); let _ = D(0); ("x", 8usize) })
}
fn f4(a0: Option<D>) -> Option<u8> {
    let v26: u8 = pick((match E::B(7, true) { E::A(v23) => false, E::B(v24, v25) if v25 => false, _ => false }), 3u8, 6u8);
    None::<u8>
}
fn f5(a0: &'static str, a1: i32) -> D {
    let mut v36: u8 = (if ((5usize) < (5usize)) { pick((false && true), 1u8, 7u8) } else { let v29 = |v28: u8| { (E::B(4, false), "x") }; let _ = v29(3u8); let _ = v29(1); for v30 in 0..3u8 { let v31: bool = false;
if v31 { break }     if v31 { if let Some(v32) = Some(D(7)) { let v34 = |v33: u8| { let _ = P { a: D(3), b: 3, c: D(13) }; D(3) }; let _ = v34(7u8); let _ = v34(1);
    let mut v35: bool = v31; } } else { let _ = P { a: D(0), b: 0, c: D(10) }; } } 4u8 });
    D(6)
}
fn main() {
    show!("f0"); let _ = f0(pick(true, E::A(D(6)), E::B(1, false)));
    show!("f0"); let _ = f0((if true { E::C } else { E::B(7, true) }));
    show!("f0"); let _ = f0(E::A(D(2)));
    show!("f0"); let _ = f0(E::B(0u8, true));
    show!("f1"); let _ = f1(Some(8u8), Vec::<D>::new());
    show!("f1"); let _ = f1(None::<u8>, (match E::B(7, true) { E::A(v13) => Vec::<D>::new(), E::B(v14, v15) if v15 => Vec::<D>::new(), _ => Vec::<D>::new() }));
    show!("f1"); let _ = f1(Some(5u8), once(|| Vec::<D>::new()));
    show!("f1"); let _ = f1(pick(false, None::<u8>, None::<u8>), Vec::<D>::new());
    show!("f2"); let _ = f2(pick(true, E::C, E::C), 1);
    show!("f2"); let _ = f2(pick(false, E::B(4, false), E::B(4, false)), 0);
    show!("f2"); let _ = f2(pick(true, E::A(D(3)), E::A(D(6))), 0);
    show!("f2"); let _ = f2(E::A(D(8)), 4);
    show!("f3"); let _ = f3((match E::B(7, true) { E::A(v19) => Some(D(2)), E::B(v20, v21) if v21 => None::<D>, _ => None::<D> }), Vec::<usize>::new());
    show!("f3"); let _ = f3(Some(D(5)), (if true { Vec::<usize>::new() } else { let _ = Some(8); show!(2usize); Vec::<usize>::new() }));
    show!("f3"); let _ = f3((match Some((4u8, E::A(D(6)))) { Some(v22) => None::<D>, None => Some(D(7)) }), Vec::<usize>::new());
    show!("f3"); let _ = f3(Some(D(3)), pick(true, Vec::<usize>::new(), Vec::<usize>::new()));
    show!("f4"); let _ = f4(Some(D(2)));
    show!("f4"); let _ = f4((if false { let mut v27: Option<D> = Some(D(1)); let _ = D(4); Some(D(6)) } else { Some(D(6)) }));
    show!("f4"); let _ = f4(once(|| Some(D(6))));
    show!("f4"); let _ = f4(Some(D(4)));
    show!("f5"); let _ = f5(p("x"), once(|| 6));
    show!("f5"); let _ = f5(p("x"), ((4 + 6) % 60));
    show!("f5"); let _ = f5(p(""), ((6u8) as i32));
    show!("f5"); let _ = f5((match E::B(4, false) { E::A(v37) => "yy", E::B(v38, v39) if v39 => "", _ => "" }), 1);
}

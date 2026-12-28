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
fn f0() -> D {
    (match E::B(8u8, true) { E::A(v1) => D(0), E::B(v2, v3) if v3 => D(3), _ => D(8) })
}
fn f1(a0: Vec<u8>, a1: P, a2: Option<usize>) -> Option<E> {
    (match None::<(i32, bool)> { Some(v4) => Some(E::A(D(6))), None => None::<E> })
}
fn f2(a0: i32) -> E {
    let mut v13: Option<&'static str> = Some(p(""));
    let mut v26: D = ({ (match E::A(D(7)) { E::A(v14) => f0(), E::B(v15, v16) if v16 => (if v16 { for v17 in 0..3u8 { if !(a0 < 5) { let _ = (E::C, false);
    let mut v18: u8 = v17; } else { if v16 { let v20 = |v19: u8| { D(3) }; let _ = v20(1u8); let _ = v20(0);
    for v21 in 0..2u8 { v13 = Some("x");
if v16 { break }     if true { let mut v22: u8 = v17;
    let mut v23: usize = 6usize; } } } }
if true { continue }     let mut v24: i32 = 4; } D(7) } else { let v25: usize = 1usize; if true { v13 = Some("x");
    v13 = Some("x"); } else {  } D(2) }), _ => D(6) }) });
    E::B(4, false)
}
fn f3(a0: usize, a1: (&'static str, &'static str)) -> E {
    let mut v30: usize = ({ if let Some(v28) = pick(false, Some(Vec::<&'static str>::new()), Some(Vec::<&'static str>::new())) { show!(a0);
    let v29: usize = 2usize; } p(("x").len()) });
    v30 = a0;
    show!((match ({ for v31 in 0..3u8 { let mut v33: P = P { c: (P { c: D(4), b: v31, a: D(5) }).a, b: v31, a: (match Some(v30) { Some(v32) => (P { a: D(3), b: 3, c: D(13) }).a, None => mk(1u8) }) };
    let mut v34: E = E::A(D(7)); } let v36 = |v35: u8| { let v37: D = D(7); Some("") }; let _ = v36(6u8); let _ = v36(7); Some(7u8) }) { Some(v38) => v38, None => 6u8 }));
    E::B(4, false)
}
fn f4(a0: D) -> Option<P> {
    pick((5 < 0), None::<P>, None::<P>)
}
fn f5(a0: Option<usize>, a1: D) -> Option<&'static str> {
    show!(once(|| pick((true && true), 8u8, (P { a: D(8), b: 8, c: D(18) }).b)));
    for v45 in 0..2u8 { for v46 in 0..3u8 { for v47 in 0..4u8 { show!(v46);
    let mut v48: E = E::B(1, false); }
if true { continue }     let mut v49: Option<i32> = None::<i32>; }
    show!(5); }
    Some("yy")
}
fn main() {
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f0"); let _ = f0();
    show!("f1"); let _ = f1((match Some(Some(3)) { Some(v5) => Vec::<u8>::new(), None => Vec::<u8>::new() }), P { a: D(5), b: 5, c: D(15) }, None::<usize>);
    show!("f1"); let _ = f1((match E::B(1, false) { E::A(v6) => Vec::<u8>::new(), E::B(v7, v8) if v8 => Vec::<u8>::new(), _ => Vec::<u8>::new() }), P { a: D(3), b: 3, c: D(13) }, None::<usize>);
    show!("f1"); let _ = f1((match E::A(D(3)) { E::A(v9) => Vec::<u8>::new(), E::B(v10, v11) if v11 => Vec::<u8>::new(), _ => Vec::<u8>::new() }), P { a: D(6), b: 6, c: D(16) }, Some(1usize));
    show!("f1"); let _ = f1(({ let mut v12: Vec<u8> = Vec::new(); v12.push(6u8); v12 }), P { c: D(4), b: 0u8, a: D(4) }, None::<usize>);
    show!("f2"); let _ = f2(((2u8) as i32));
    show!("f2"); let _ = f2(once(|| 2));
    show!("f2"); let _ = f2((match Some((E::A(D(3)), 5)) { Some(v27) => 2, None => 3 }));
    show!("f2"); let _ = f2(((1u8) as i32));
    show!("f3"); let _ = f3(pick(true, 3usize, 6usize), ("", "x"));
    show!("f3"); let _ = f3(((3usize + 4usize) % 60), ("yy", "yy"));
    show!("f3"); let _ = f3(("x").len(), ("x", "x"));
    show!("f3"); let _ = f3(((7u8) as usize), (match E::A(D(6)) { E::A(v39) => ("yy", ""), E::B(v40, v41) if v41 => ("", ""), _ => ("", "x") }));
    show!("f4"); let _ = f4(D(5u8));
    show!("f4"); let _ = f4((match E::C { E::A(v42) => D(0), E::B(v43, v44) if v44 => D(1), _ => D(4) }));
    show!("f4"); let _ = f4((P { a: D(0), b: 0, c: D(10) }).c);
    show!("f4"); let _ = f4(D(5u8));
    show!("f5"); let _ = f5((match E::C { E::A(v50) => Some(3usize), E::B(v51, v52) if v52 => Some(3usize), _ => Some(1usize) }), D(2));
    show!("f5"); let _ = f5(Some(7usize), D(0u8));
    show!("f5"); let _ = f5(pick(true, Some(2usize), Some(2usize)), D(7));
    show!("f5"); let _ = f5(Some(7usize), mk(4u8));
}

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
fn f0(a0: Vec<i32>, a1: E) -> E {
    E::A(mk(8u8))
}
fn f1(a0: bool, a1: u8) -> E {
    (if a0 { let v3: Option<i32> = None::<i32>; if true { return E::C; } E::C } else { let v5 = |v4: u8| { if false { let _ = None::<usize>; } (P { a: D(2), b: 2, c: D(12) }, D(4)) }; let _ = v5(1u8); let _ = v5(1); E::A(D(6)) })
}
fn f2(a0: D, a1: Option<u8>, a2: Option<&'static str>) -> (E, bool) {
    (E::A(D(7)), true)
}
fn f3(a0: D) -> D {
    for v12 in 0..4u8 { if ((7u8) == (0u8)) { continue }     let v13: u8 = v12; }
    let v16: (D, (E, D)) = (if once(|| (false && true)) { (a0, (E::B(1, false), D(1))) } else { if let Some(v15) = (match once(|| Some((D(3), 5u8))) { Some(v14) => None::<usize>, None => Some(5usize) }) { show!(4u8); } (D(0), (E::A(D(0)), D(5))) });
    D(0)
}
fn f4(a0: D, a1: bool, a2: Option<u8>) -> &'static str {
    let mut v29: E = (match E::A(a0) { E::A(v25) => (match Some((2u8, 4usize)) { Some(v28) => f0(Vec::<i32>::new(), E::B(7, true)), None => E::A(v25) }), E::B(v26, v27) if v27 => E::A(D(6)), _ => E::C });
    "yy"
}
fn f5(a0: u8, a1: u8, a2: &'static str) -> (usize, D) {
    show!(p(""));
    let v39 = |v38: u8| { let v40: u8 = once(|| (3 as u8)); D(7) }; let _ = v39(6u8); let _ = v39(1);
    (1usize, D(5))
}
fn main() {
    show!("f0"); let _ = f0(({ let mut v1: Vec<i32> = Vec::new(); v1.push(0); v1 }), ({ E::A(D(6)) }));
    show!("f0"); let _ = f0(Vec::<i32>::new(), E::B(3u8, false));
    show!("f0"); let _ = f0(({ let mut v2: Vec<i32> = Vec::new(); v2.push(2); v2 }), E::B(8u8, false));
    show!("f0"); let _ = f0((if false { Vec::<i32>::new() } else { let _ = Vec::<P>::new(); let _ = D(4); Vec::<i32>::new() }), E::A(D(0)));
    show!("f1"); let _ = f1(!false, ((8u8 + 6u8) % 60));
    show!("f1"); let _ = f1(pick(false, true, false), 1u8);
    show!("f1"); let _ = f1((8 < 5), 1u8);
    show!("f1"); let _ = f1(true, risk(7u8));
    show!("f2"); let _ = f2(mk(8u8), ({ let _ = P { a: D(5), b: 5, c: D(15) }; Some(5u8) }), Some(""));
    show!("f2"); let _ = f2(mk(2u8), Some(4u8), Some("x"));
    show!("f2"); let _ = f2(({ let v7 = |v6: u8| { let mut v8: i32 = 7; let v10 = |v9: u8| { 2u8 }; let _ = v10(4u8); let _ = v10(4); Some(true) }; let _ = v7(4u8); let _ = v7(1); let v11: Option<&'static str> = Some(""); D(5) }), Some(0u8), Some("yy"));
    show!("f2"); let _ = f2(D(3u8), app(|_| Some(1u8), 8u8), Some("x"));
    show!("f3"); let _ = f3((if true { let v18 = |v17: u8| { let mut v19: usize = 7usize; P { a: D(8), b: 8, c: D(18) } }; let _ = v18(2u8); let _ = v18(6); D(2) } else { D(3) }));
    show!("f3"); let _ = f3(mk(1u8));
    show!("f3"); let _ = f3(mk(1u8));
    show!("f3"); let _ = f3((if true { for v20 in 0..2u8 { for v21 in 0..3u8 { let _ = D(6); }
if false { break }     show!(v20); } for v22 in 0..3u8 { let _ = P { a: D(3), b: 3, c: D(13) };
    show!(4usize); } D(0) } else { let mut v23: &'static str = "x"; let mut v24: Vec<P> = Vec::<P>::new(); D(6) }));
    show!("f4"); let _ = f4((match Some((false, D(1))) { Some(v30) => D(2), None => D(0) }), true, Some(3u8));
    show!("f4"); let _ = f4((match E::C { E::A(v31) => D(3), E::B(v32, v33) if v33 => D(4), _ => D(7) }), true, None::<u8>);
    show!("f4"); let _ = f4(D(7u8), (match Some(3u8) { Some(v34) => true, None => false }), Some(8u8));
    show!("f4"); let _ = f4((match E::B(4, false) { E::A(v35) => D(5), E::B(v36, v37) if v37 => D(1), _ => D(1) }), false, Some(5u8));
    show!("f5"); let _ = f5(once(|| 4u8), size(D(1)), "yy");
    show!("f5"); let _ = f5(risk(5u8), pick(true, 2u8, 3u8), "x");
    show!("f5"); let _ = f5(((4usize) as u8), ((2u8 + 5u8) % 60), "yy");
    show!("f5"); let _ = f5(size(D(5)), ((4u8) * 1u8 % 20), "yy");
}

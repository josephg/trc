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
fn f0(a0: Vec<D>, a1: usize) -> E {
    let v2: ((P, &'static str), D) = pick(!true, (match Some(None::<i32>) { Some(v1) => ((P { a: D(2), b: 2, c: D(12) }, ""), D(4)), None => ((P { a: D(0), b: 0, c: D(10) }, "yy"), D(6)) }), pick(true, ((P { a: D(3), b: 3, c: D(13) }, ""), D(4)), ((P { a: D(6), b: 6, c: D(16) }, "x"), D(8))));
    let mut v4: u8 = ({ (match Some(true) { Some(v3) => ((5u8 + 2u8) % 60), None => pick(false, 0u8, 8u8) }) });
    if let Some(v5) = Some(({ (8, P { a: D(6), b: 6, c: D(16) }) })) { v4 = (match E::A(D(0)) { E::A(v6) => v4, E::B(v7, v8) if v8 => (a1 as u8), _ => 4u8 });
    v4 = v4; }
    show!(v4);
    let mut v9: i32 = (((v4 + { v4 = v4; v4 }) % 90) as i32);
    let v10: D = mk(v4);
    let mut v11: u8 = v4;
    let _ = P { c: v10, b: v11, a: pick(once(|| true), mk(v11), (P { a: D(3), b: 3, c: D(13) }).a) };
    let v13 = |v12: u8| { for v14 in 0..4u8 { let _ = app(|_| (a1, (match Some("") { Some(v15) => E::A(D(3)), None => E::C })), 8u8);
if (true || false) { continue }     show!(a0.len()); } pick(app(|_| true, 4u8), (match E::C { E::A(v16) => "yy", E::B(v17, v18) if v18 => "", _ => "" }), p("yy")) }; let _ = v13(4u8); let _ = v13(1);
    let v19: usize = (((risk(8u8) + ((v11 + v11) % 60)) % 60) as usize);
    let _ = pick(({ !false }), ({ P { c: D(1), b: v11, a: D(7) } }), app(|_| (if false { P { a: D(4), b: 4, c: D(14) } } else { for v20 in 0..2u8 { let _ = (v11, (match pick(false, E::C, E::C) { E::A(v21) => "yy", E::B(v22, v23) if v23 => p("yy"), _ => p("yy") }));
if (true && false) { break } } let _ = once(|| Some(((v9 + v9) % 60))); P { a: D(8), b: 8, c: D(18) } }), 3u8));
    E::C
}
fn f1(a0: D) -> bool {
    show!(p(""));
    ((6usize) < (1usize))
}
fn f2() -> P {
    let v26: u8 = p(((8u8 + ((4u8 + 5u8) % 60)) % 60));
    if let Some(v27) = Some(("yy", v26)) { let v28: (&'static str, D) = ("yy", D(3));
    for v29 in 0..2u8 { if true { let v31 = |v30: u8| { E::A(D(3)) }; let _ = v31(7u8); let _ = v31(5); } else { show!(3); }
if false { break }     for v32 in 0..4u8 { show!(7usize); } } }
    P { a: D(8), b: 8, c: D(18) }
}
fn f3(a0: (E, u8)) -> bool {
    (((7 + 1) % 60) < 3)
}
fn f4(a0: D) -> u8 {
    (P { c: a0, b: 5u8, a: D(7) }).b
}
fn f5(a0: &'static str, a1: usize) -> Vec<usize> {
    (if false { for v35 in 0..3u8 { let _ = P { a: D(7), b: 7, c: D(17) };
    show!(v35); } Vec::<usize>::new() } else { show!(true); Vec::<usize>::new() })
}
fn main() {
    show!("f0"); let _ = f0(once(|| Vec::<D>::new()), ("yy").len());
    show!("f0"); let _ = f0(Vec::<D>::new(), ((2usize) * 4usize % 20));
    show!("f0"); let _ = f0((match Some(P { a: D(5), b: 5, c: D(15) }) { Some(v24) => Vec::<D>::new(), None => Vec::<D>::new() }), 2usize);
    show!("f0"); let _ = f0(({ let mut v25: Vec<D> = Vec::new(); v25.push(D(4)); v25 }), 7usize);
    show!("f1"); let _ = f1(D(3u8));
    show!("f1"); let _ = f1(pick(false, D(5), D(7)));
    show!("f1"); let _ = f1(pick(true, D(8), D(6)));
    show!("f1"); let _ = f1(({ D(0) }));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3((match None::<i32> { Some(v33) => (E::A(D(3)), 2u8), None => (E::B(4, false), 7u8) }));
    show!("f3"); let _ = f3((E::B(4, false), 6u8));
    show!("f3"); let _ = f3((E::A(D(6)), 4u8));
    show!("f3"); let _ = f3((E::B(4, false), 7u8));
    show!("f4"); let _ = f4(D(8u8));
    show!("f4"); let _ = f4(D(5));
    show!("f4"); let _ = f4((match Some(true) { Some(v34) => D(8), None => D(2) }));
    show!("f4"); let _ = f4(pick(false, D(0), D(7)));
    show!("f5"); let _ = f5("x", 1usize);
    show!("f5"); let _ = f5(p(""), ((2usize + 4usize) % 60));
    show!("f5"); let _ = f5(p("yy"), ((8usize + 7usize) % 60));
    show!("f5"); let _ = f5(p("yy"), ((2u8) as usize));
}

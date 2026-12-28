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
fn f0(a0: bool, a1: Vec<E>, a2: &'static str) -> Vec<D> {
    let v1: u8 = ({ if a0 {  } show!(0usize); 6u8 });
    Vec::<D>::new()
}
fn f1(a0: &'static str, a1: u8) -> P {
    (if (true || true) { let mut v3: u8 = 5u8; P { a: D(4), b: 4, c: D(14) } } else { show!(a0); P { a: D(1), b: 1, c: D(11) } })
}
fn f2(a0: Option<P>, a1: D) -> u8 {
    let v11 = |v10: u8| { (P { a: D(7), b: 7, c: D(17) }, (None::<D>).more()) }; let _ = v11(3u8); let _ = v11(7);
    6u8
}
fn f3(a0: D) -> Vec<i32> {
    if once(|| false) { return (match None::<&'static str> { Some(v12) => Vec::<i32>::new(), None => Vec::<i32>::new() }); }
    let _ = pick(({ let v25: bool = pick((({ for v13 in 0..3u8 { let _ = once(|| P { c: app(|_| D(3), 4u8), b: f2(Some(P { a: D(4), b: 4, c: D(14) }), D(1)), a: app(|_| D(0), 5u8) });
    let _ = (if ((match Some(D(5)) { Some(v14) => false, None => true }) || (match E::B(7, true) { E::A(v15) => true, E::B(v16, v17) if v17 => false, _ => true })) { ({ let mut v18: Vec<D> = Vec::new(); v18.push((match E::A(D(0)) { E::A(v19) => D(3), E::B(v20, v21) if v21 => D(3), _ => D(6) })); v18 }) } else { ({ let mut v22: Vec<D> = Vec::new(); v22.push(D(5u8)); v22 }) }); } 1u8 }) == ((7u8) * 8u8 % 20)), ((app(|_| 6u8, 6u8)) < ((P { a: D(4), b: 4, c: D(14) }).b)), (match (Some(6u8)).map(|v23| 3u8) { Some(v24) => ((6usize) < (6usize)), None => false })); let mut v26: i32 = 3; true }), P { a: D(0), b: 0, c: D(10) }, P { a: D(3), b: 3, c: D(13) });
    Vec::<i32>::new()
}
fn f4(a0: u8) -> usize {
    (match (Some(4u8)).map(|v30| "yy") { Some(v31) => 3usize, None => 2usize })
}
fn f5(a0: (u8, bool), a1: i32) -> &'static str {
    p("yy")
}
fn main() {
    show!("f0"); let _ = f0(pick(false, true, true), Vec::<E>::new(), "yy");
    show!("f0"); let _ = f0(((5u8) < (4u8)), Vec::<E>::new(), "");
    show!("f0"); let _ = f0((false && false), Vec::<E>::new(), "yy");
    show!("f0"); let _ = f0(({ let v2: &'static str = "x"; let _ = Some(8); true }), Vec::<E>::new(), "yy");
    show!("f1"); let _ = f1(p("x"), (match E::B(1, false) { E::A(v4) => 0u8, E::B(v5, v6) if v6 => v5, _ => 8u8 }));
    show!("f1"); let _ = f1(p(""), risk(2u8));
    show!("f1"); let _ = f1((match E::A(D(0)) { E::A(v7) => "", E::B(v8, v9) if v9 => "", _ => "yy" }), 0u8);
    show!("f1"); let _ = f1(p("yy"), pick(false, 2u8, 7u8));
    show!("f2"); let _ = f2(Some(P { a: D(1), b: 1, c: D(11) }), D(3u8));
    show!("f2"); let _ = f2(pick(true, Some(P { a: D(0), b: 0, c: D(10) }), Some(P { a: D(2), b: 2, c: D(12) })), D(5));
    show!("f2"); let _ = f2(Some(P { a: D(7), b: 7, c: D(17) }), ({ let _ = E::C; D(7) }));
    show!("f2"); let _ = f2(Some(P { a: D(7), b: 7, c: D(17) }), mk(7u8));
    show!("f3"); let _ = f3((match E::C { E::A(v27) => D(2), E::B(v28, v29) if v29 => D(1), _ => D(0) }));
    show!("f3"); let _ = f3(D(1u8));
    show!("f3"); let _ = f3(D(3));
    show!("f3"); let _ = f3(D(4u8));
    show!("f4"); let _ = f4(((4u8 + 6u8) % 60));
    show!("f4"); let _ = f4(({ let _ = E::B(4, false); show!("x"); 1u8 }));
    show!("f4"); let _ = f4((match E::A(D(6)) { E::A(v32) => 4u8, E::B(v33, v34) if v34 => v33, _ => 3u8 }));
    show!("f4"); let _ = f4((match None::<u8> { Some(v35) => v35, None => 0u8 }));
    show!("f5"); let _ = f5((if false { (1u8, true) } else { let v36: Option<(u8, i32)> = Some((2u8, 5)); (8u8, false) }), 5);
    show!("f5"); let _ = f5((8u8, false), 7);
    show!("f5"); let _ = f5((6u8, false), ({ for v37 in 0..4u8 { let v38: Vec<D> = Vec::<D>::new();
if false { break }     for v39 in 0..4u8 { let v40: E = E::C;
    let _ = E::A(D(6)); } } show!(3u8); 4 }));
    show!("f5"); let _ = f5(pick(true, (6u8, true), (6u8, true)), 1);
}

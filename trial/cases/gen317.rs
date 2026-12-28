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
fn f0(a0: P) -> D {
    if let Some(v1) = Some(Vec::<u8>::new()) { let mut v2: P = once(|| P { c: D(1), b: 4u8, a: D(0) });
    let _ = Some(D(8)); }
    D(1)
}
fn f1(a0: Vec<&'static str>) -> u8 {
    (((if true { let v5: E = E::C; 3u8 } else { 2u8 }) + 4u8) % 60)
}
fn f2(a0: D) -> Option<D> {
    Some(a0)
}
fn f3(a0: Vec<usize>, a1: D) -> &'static str {
    p("yy")
}
fn f4(a0: (u8, P), a1: D) -> D {
    D(pick(true, 5u8, 0u8))
}
fn f5(a0: &'static str) -> Option<u8> {
    for v15 in 0..3u8 { let _ = ({ let v16: u8 = v15; E::A(f0(P { a: D(0), b: 0, c: D(10) })) });
if once(|| false) { continue }     let v18: P = pick((if false { (false && false) } else { let mut v17: bool = true; false }), P { a: D(0), b: 0, c: D(10) }, P { a: D(0), b: 0, c: D(10) }); }
    None::<u8>
}
fn main() {
    show!("f0"); let _ = f0(P { c: D(8), b: 1u8, a: D(7) });
    show!("f0"); let _ = f0((match Some((P { a: D(0), b: 0, c: D(10) }, 2u8)) { Some(v3) => P { a: D(6), b: 6, c: D(16) }, None => P { a: D(0), b: 0, c: D(10) } }));
    show!("f0"); let _ = f0(P { c: D(2), b: 2u8, a: D(5) });
    show!("f0"); let _ = f0(({ let _ = D(2); let mut v4: D = D(6); P { a: D(7), b: 7, c: D(17) } }));
    show!("f1"); let _ = f1(({ let mut v6: Vec<&'static str> = Vec::new(); v6.push("yy"); v6 }));
    show!("f1"); let _ = f1(Vec::<&'static str>::new());
    show!("f1"); let _ = f1(({ let mut v7: Vec<&'static str> = Vec::new(); v7.push("x"); v7 }));
    show!("f1"); let _ = f1((if true { show!(0); Vec::<&'static str>::new() } else { let _ = Some(true); let v8: D = D(1); Vec::<&'static str>::new() }));
    show!("f2"); let _ = f2((if false { let v10 = |v9: u8| { D(3) }; let _ = v10(6u8); let _ = v10(2); D(7) } else { let _ = ("yy", 0u8); D(5) }));
    show!("f2"); let _ = f2((P { a: D(2), b: 2, c: D(12) }).c);
    show!("f2"); let _ = f2(f0(P { a: D(5), b: 5, c: D(15) }));
    show!("f2"); let _ = f2((match Some((E::C, E::B(4, false))) { Some(v11) => D(1), None => D(0) }));
    show!("f3"); let _ = f3(Vec::<usize>::new(), pick(true, D(6), D(3)));
    show!("f3"); let _ = f3(Vec::<usize>::new(), (match Some(7) { Some(v12) => D(8), None => D(0) }));
    show!("f3"); let _ = f3(({ let mut v13: Vec<usize> = Vec::new(); v13.push(1usize); v13 }), mk(0u8));
    show!("f3"); let _ = f3(({ let mut v14: Vec<usize> = Vec::new(); v14.push(5usize); v14 }), f0(P { a: D(4), b: 4, c: D(14) }));
    show!("f4"); let _ = f4((1u8, P { a: D(2), b: 2, c: D(12) }), D(1));
    show!("f4"); let _ = f4((2u8, P { a: D(0), b: 0, c: D(10) }), D(6));
    show!("f4"); let _ = f4((7u8, P { a: D(0), b: 0, c: D(10) }), D(7));
    show!("f4"); let _ = f4((7u8, P { a: D(8), b: 8, c: D(18) }), D(3));
    show!("f5"); let _ = f5(p(""));
    show!("f5"); let _ = f5(p("x"));
    show!("f5"); let _ = f5(p("yy"));
    show!("f5"); let _ = f5((match Some(Some("x")) { Some(v19) => "yy", None => "yy" }));
}

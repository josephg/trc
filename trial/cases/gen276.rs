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
fn f0(a0: E) -> Vec<D> {
    ({ let mut v1: Vec<D> = Vec::new(); v1.push(mk(0u8)); v1 })
}
fn f1(a0: D) -> Vec<D> {
    let mut v12: D = (match Some(a0) { Some(v2) => D((if false { let _ = ((match (match Some(3u8) { Some(v3) => E::A(D(3)), None => E::A(D(0)) }) { E::A(v4) => 1u8, E::B(v5, v6) if v6 => v5, _ => 7u8 }), false); let mut v7: Option<P> = None::<P>; 5u8 } else { let _ = v2; let v9 = |v8: u8| { let v10: Vec<Option<i32>> = Vec::<Option<i32>>::new(); if false { show!("yy");
    let mut v11: usize = 6usize; } D(3) }; let _ = v9(2u8); let _ = v9(1); 7u8 })), None => D(4) });
    Vec::<D>::new()
}
fn f2() -> &'static str {
    let mut v13: ((D, bool), u8) = ((mk(5u8), true), 1u8);
    "yy"
}
fn f3(a0: u8, a1: Option<u8>) -> E {
    let v15 = |v14: u8| { Some(({ if (a0 == (0u8)) { let v16: D = D(app(|_| p(0u8), 3u8));
    show!((match Some(v14) { Some(v17) => ({ let _ = ({ let mut v18: D = mk(v17); let _ = (match (if false { show!(app(|_| (match (match Some(Vec::<E>::new()) { Some(v19) => E::B(1, false), None => E::B(4, false) }) { E::A(v20) => pick(true, 3, 8), E::B(v21, v22) if v22 => (match Some(true) { Some(v23) => 0, None => 3 }), _ => 8 }), 2u8)); Some(Some(6usize)) } else { Some(Some(0usize)) }) { Some(v24) => P { a: D(1), b: 1, c: D(11) }, None => P { a: D(6), b: 6, c: D(16) } }); (8u8, 8) }); "" }), None => "yy" })); } let v25: usize = 0usize; E::B(1, false) })) }; let _ = v15(4u8); let _ = v15(2);
    E::B(4, false)
}
fn f4() -> D {
    let _ = ({ let mut v31: Vec<&'static str> = Vec::new(); v31.push(p("yy")); v31 });
    let mut v33: usize = pick(((3u8) < ((D(6)).get())), (if false { let _ = E::B(4, false); 6usize } else { if true { let v32: E = E::A(D(0)); } 3usize }), 8usize);
    D(7)
}
fn f5(a0: u8, a1: E) -> Vec<u8> {
    once(|| Vec::<u8>::new())
}
fn main() {
    show!("f0"); let _ = f0(E::A(D(8)));
    show!("f0"); let _ = f0(pick(false, E::A(D(0)), E::B(4, false)));
    show!("f0"); let _ = f0(E::A(D(1)));
    show!("f0"); let _ = f0(E::A(D(8)));
    show!("f1"); let _ = f1(mk(0u8));
    show!("f1"); let _ = f1(D(6u8));
    show!("f1"); let _ = f1(once(|| D(4)));
    show!("f1"); let _ = f1(mk(8u8));
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(((3u8) * 3u8 % 20), (match Some(P { a: D(6), b: 6, c: D(16) }) { Some(v26) => Some(7u8), None => None::<u8> }));
    show!("f3"); let _ = f3(risk(6u8), Some(5u8));
    show!("f3"); let _ = f3((if false { 3u8 } else { for v27 in 0..2u8 { let v28: u8 = v27;
    let v30 = |v29: u8| { "x" }; let _ = v30(3u8); let _ = v30(3); } 2u8 }), Some(2u8));
    show!("f3"); let _ = f3(pick(false, 3u8, 6u8), None::<u8>);
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f4"); let _ = f4();
    show!("f5"); let _ = f5(risk(6u8), app(|_| E::A(D(0)), 3u8));
    show!("f5"); let _ = f5(pick(false, 1u8, 0u8), E::C);
    show!("f5"); let _ = f5(once(|| 1u8), E::A(D(5)));
    show!("f5"); let _ = f5((P { a: D(4), b: 4, c: D(14) }).b, (match Some(D(3)) { Some(v34) => E::A(D(3)), None => E::B(1, false) }));
}

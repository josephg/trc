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
fn f0(a0: bool) -> D {
    let _ = ({ let mut v1: Vec<D> = Vec::new(); v1.push(app(|_| (P { a: D(5), b: 5, c: D(15) }).a, 2u8)); v1 });
    let mut v3: bool = (match Some(app(|_| 4u8, 0u8)) { Some(v2) => a0, None => ({ ((7u8) < (3u8)) }) });
    v3 = ((match E::A(D(6)) { E::A(v4) => 0, E::B(v5, v6) if v6 => 4, _ => 7 }) < 0);
    D(0)
}
fn f1(a0: Vec<D>) -> Vec<&'static str> {
    ({ let mut v9: Vec<&'static str> = Vec::new(); v9.push(p("yy")); v9 })
}
fn f2(a0: u8, a1: bool, a2: D) -> u8 {
    (match Some(7) { Some(v17) => a0, None => a0 })
}
fn f3(a0: D) -> E {
    let v19: u8 = ({ let _ = a0; let _ = ({ let mut v18: Vec<i32> = Vec::new(); v18.push(once(|| 3)); v18 }); P { a: D(8), b: 8, c: D(18) } }).b;
    E::A(D(3))
}
fn f4(a0: Option<u8>) -> P {
    show!((if ({ false }) { 7usize } else { 8usize }));
    P { a: D(0), b: 0, c: D(10) }
}
fn f5() -> u8 {
    let v28 = |v27: u8| { let _ = (Some(v27)).map(|v29| v29); let _ = once(|| ({ let _ = (({ show!(5); P { a: D(3), b: 3, c: D(13) } }), E::C); let v30: E = E::A(D(0)); ("", 3u8) })); v27 }; let _ = v28(7u8); let _ = v28(2);
    0u8
}
fn main() {
    show!("f0"); let _ = f0(({ let mut v7: u8 = 4u8; false }));
    show!("f0"); let _ = f0(app(|_| false, 1u8));
    show!("f0"); let _ = f0(((1usize) < (4usize)));
    show!("f0"); let _ = f0((match Some("yy") { Some(v8) => false, None => true }));
    show!("f1"); let _ = f1((match Some(2u8) { Some(v10) => Vec::<D>::new(), None => Vec::<D>::new() }));
    show!("f1"); let _ = f1((match E::A(D(0)) { E::A(v11) => Vec::<D>::new(), E::B(v12, v13) if v13 => Vec::<D>::new(), _ => Vec::<D>::new() }));
    show!("f1"); let _ = f1((match E::A(D(3)) { E::A(v14) => Vec::<D>::new(), E::B(v15, v16) if v16 => Vec::<D>::new(), _ => Vec::<D>::new() }));
    show!("f1"); let _ = f1(pick(false, Vec::<D>::new(), Vec::<D>::new()));
    show!("f2"); let _ = f2(((5u8 + 3u8) % 60), false, D(7));
    show!("f2"); let _ = f2(((1u8) * 1u8 % 20), ((5u8) == (7u8)), D(0));
    show!("f2"); let _ = f2(size(D(2)), pick(false, true, false), D(3));
    show!("f2"); let _ = f2(((0u8 + 6u8) % 60), false, D(3));
    show!("f3"); let _ = f3(D(3u8));
    show!("f3"); let _ = f3(D(2u8));
    show!("f3"); let _ = f3((if true { let v21 = |v20: u8| { let v23 = |v22: u8| { show!(6u8); 0u8 }; let _ = v23(2u8); let _ = v23(2); E::A(D(3)) }; let _ = v21(3u8); let _ = v21(8); let mut v24: u8 = 6u8; D(1) } else { if false { let _ = Some(4); } else {  } let _ = Vec::<P>::new(); D(2) }));
    show!("f3"); let _ = f3(mk(2u8));
    show!("f4"); let _ = f4((Some(3u8)).map(|v25| v25));
    show!("f4"); let _ = f4(Some(6u8));
    show!("f4"); let _ = f4((match Some(E::A(D(3))) { Some(v26) => Some(8u8), None => Some(7u8) }));
    show!("f4"); let _ = f4(None::<u8>);
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

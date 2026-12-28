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
fn f0(a0: (usize, D)) -> bool {
    !(pick(true, true, false))
}
fn f1() -> usize {
    ((5usize + ((5u8) as usize)) % 60)
}
fn f2(a0: D) -> bool {
    if once(|| pick(false, true, false)) { if true { if let Some(v9) = None::<D> { let _ = a0; }
    if true { if true { let mut v10: (D, Vec<bool>) = (D(3), Vec::<bool>::new());
    let mut v11: u8 = 6u8; } else {  }
    let _ = D(4); } else { let _ = (6, true); } } else { let v13 = |v12: u8| { show!(0usize); let mut v14: u8 = 3u8; 4 }; let _ = v13(6u8); let _ = v13(2); }
    show!("x"); } else { if let Some(v15) = Some(E::B(4, false)) { show!(0u8); } }
    false
}
fn f3(a0: Option<E>, a1: u8, a2: Option<bool>) -> bool {
    show!(({ for v17 in 0..4u8 { let mut v28: &'static str = (match pick((0 == 7), pick(false, None::<(bool, D)>, Some((true, D(7)))), Some((false, D(6)))) { Some(v18) => (match Some(6) { Some(v19) => p(""), None => ({ let _ = mk((if (if true { true } else { let _ = (if !(match None::<u8> { Some(v20) => false, None => true }) { if let Some(v21) = Some(Some(E::C)) { let mut v24: i32 = (match v21 { Some(v22) => (((match Some("x") { Some(v23) => 7, None => 2 }) + 1) % 60), None => ((((1usize) as i32) + (if true { 7 } else { 5 })) % 60) }); } let v25: u8 = v17; D(6) } else { D(3) }); let v26: Option<D> = Some(D(6)); true }) { let v27: usize = 1usize; 1u8 } else { v17 })); show!(0u8); "" }) }), None => "yy" }); } a1 }));
    true
}
fn f4(a0: D) -> E {
    E::A((P { a: D(4), b: 4, c: D(14) }).c)
}
fn f5() -> Option<usize> {
    let _ = (D(((3u8) * 7u8 % 20)), (pick(true, None::<D>, Some(D(1)))).more());
    Some(1usize)
}
fn main() {
    show!("f0"); let _ = f0((2usize, D(5)));
    show!("f0"); let _ = f0(({ for v1 in 0..2u8 { show!(0);
if false { break }     let v3 = |v2: u8| { for v4 in 0..3u8 { if true { let mut v5: Vec<usize> = Vec::<usize>::new();
    let _ = P { a: D(2), b: 2, c: D(12) }; } else { let mut v6: D = D(0); } } let v8 = |v7: u8| { 5u8 }; let _ = v8(6u8); let _ = v8(1); Vec::<bool>::new() }; let _ = v3(6u8); let _ = v3(4); } show!(8); (7usize, D(7)) }));
    show!("f0"); let _ = f0((3usize, D(2)));
    show!("f0"); let _ = f0((8usize, D(3)));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2(D(5));
    show!("f2"); let _ = f2((P { a: D(2), b: 2, c: D(12) }).c);
    show!("f2"); let _ = f2(D(4u8));
    show!("f2"); let _ = f2((match None::<Option<u8>> { Some(v16) => D(6), None => D(8) }));
    show!("f3"); let _ = f3(({ Some(E::B(7, true)) }), ((4u8 + 1u8) % 60), None::<bool>);
    show!("f3"); let _ = f3(Some(E::B(1, false)), (match Some(D(1)) { Some(v29) => 7u8, None => 8u8 }), None::<bool>);
    show!("f3"); let _ = f3(pick(true, Some(E::B(1, false)), Some(E::A(D(3)))), 7u8, Some(false));
    show!("f3"); let _ = f3(Some(E::C), ((8u8 + 2u8) % 60), None::<bool>);
    show!("f4"); let _ = f4(app(|_| D(6), 2u8));
    show!("f4"); let _ = f4(D(3));
    show!("f4"); let _ = f4(D(4u8));
    show!("f4"); let _ = f4(mk(8u8));
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
    show!("f5"); let _ = f5();
}

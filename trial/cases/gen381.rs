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
fn f0(a0: Vec<u8>) -> u8 {
    2u8
}
fn f1() -> &'static str {
    p("x")
}
fn f2() -> &'static str {
    p("")
}
fn f3(a0: E) -> D {
    (if true { if let Some(v3) = None::<Option<u8>> { if let Some(v4) = None::<D> { let mut v5: u8 = 6u8;
    let v7 = |v6: u8| { let v8: Option<&'static str> = Some(""); (P { a: D(5), b: 5, c: D(15) }, 0) }; let _ = v7(1u8); let _ = v7(7); }
    let _ = (2usize, 8u8); } for v9 in 0..2u8 { let v10: bool = true; } D(7) } else { D(5) })
}
fn f4(a0: u8) -> i32 {
    let v12: D = mk(a0);
    let v13: Vec<&'static str> = pick(true, Vec::<&'static str>::new(), Vec::<&'static str>::new());
    let v26: i32 = ({ let mut v25: P = P { c: mk(({ a0 })), b: (if (true && false) { let v15 = |v14: u8| { let mut v18: u8 = (f3((if true { let mut v17: Option<Option<bool>> = app(|_| ({ (match Some(false) { Some(v16) => Some(None::<bool>), None => Some(None::<bool>) }) }), 7u8); E::A(D(6)) } else { show!(v14); E::C }))).eat(); let _ = (match pick((false || false), Some(D(8)), Some(D(4))) { Some(v19) => pick(((7usize) < (5usize)), ({ let mut v20: Vec<D> = Vec::new(); v20.push(D(3)); v20 }), app(|_| Vec::<D>::new(), 7u8)), None => Vec::<D>::new() }); (if (if true { let _ = Vec::<D>::new(); let _ = P { a: D(4), b: 4, c: D(14) }; true } else { let mut v21: (Option<D>, bool) = (Some(D(6)), true); true }) { let v23 = |v22: u8| { (true, E::C) }; let _ = v23(3u8); let _ = v23(0); 7 } else { let _ = (D(3), ""); 1 }) }; let _ = v15(6u8); let _ = v15(3); 1u8 } else { if false { let _ = P { a: D(1), b: 1, c: D(11) }; } else { let mut v24: D = v12; } a0 }), a: D(6) }; 0 });
    v26
}
fn f5(a0: u8) -> u8 {
    once(|| (if false { 7u8 } else { 2u8 }))
}
fn main() {
    show!("f0"); let _ = f0((match Some((3u8, 5u8)) { Some(v1) => Vec::<u8>::new(), None => Vec::<u8>::new() }));
    show!("f0"); let _ = f0(({ let v2: usize = 2usize; Vec::<u8>::new() }));
    show!("f0"); let _ = f0(pick(false, Vec::<u8>::new(), Vec::<u8>::new()));
    show!("f0"); let _ = f0(pick(true, Vec::<u8>::new(), Vec::<u8>::new()));
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f1"); let _ = f1();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f2"); let _ = f2();
    show!("f3"); let _ = f3(E::B(1u8, true));
    show!("f3"); let _ = f3(E::A(D(3)));
    show!("f3"); let _ = f3((match None::<Option<u8>> { Some(v11) => E::B(4, false), None => E::C }));
    show!("f3"); let _ = f3(pick(true, E::A(D(6)), E::A(D(3))));
    show!("f4"); let _ = f4(p(4u8));
    show!("f4"); let _ = f4((D(2)).eat());
    show!("f4"); let _ = f4(({ for v27 in 0..2u8 { let v29 = |v28: u8| { let mut v30: (D, (u8, D)) = (D(1), (4u8, D(3))); Some(D(5)) }; let _ = v29(4u8); let _ = v29(6);
if false { break }     let mut v31: bool = false; } 8u8 }));
    show!("f4"); let _ = f4(p(7u8));
    show!("f5"); let _ = f5(risk(0u8));
    show!("f5"); let _ = f5(({ show!(3u8); 5u8 }));
    show!("f5"); let _ = f5(f0(Vec::<u8>::new()));
    show!("f5"); let _ = f5(once(|| 5u8));
}

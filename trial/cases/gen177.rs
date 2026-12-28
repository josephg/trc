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
fn f0(a0: u8, a1: bool) -> bool {
    (match Some(Vec::<&'static str>::new()) { Some(v1) => a1, None => true })
}
fn f1(a0: usize, a1: bool, a2: bool) -> &'static str {
    p("yy")
}
fn f2(a0: bool) -> usize {
    0usize
}
fn f3() -> D {
    pick(app(|_| false, 7u8), D(6), D(7))
}
fn f4(a0: P, a1: u8, a2: P) -> Vec<P> {
    pick(!true, (if true { let mut v4: usize = 4usize; if false {  } Vec::<P>::new() } else { for v5 in 0..3u8 { let v6: Option<Option<D>> = Some(Some(D(1))); } Vec::<P>::new() }), Vec::<P>::new())
}
fn f5(a0: &'static str, a1: E) -> D {
    if let Some(v14) = (if (5 == 5) { let v13: (u8, Vec<P>) = ((match ({ Some(None::<&'static str>) }) { Some(v11) => p(8u8), None => ((3u8 + 7u8) % 60) }), ({ let mut v12: Vec<P> = Vec::new(); v12.push(P { c: D(2), b: 5u8, a: D(2) }); v12 })); Some(false) } else { Some(true) }) { for v15 in 0..3u8 { let v16: u8 = 1u8;
    for v17 in 0..2u8 { let mut v18: usize = 5usize;
    let _ = E::A(D(6)); } } }
    D(8)
}
fn main() {
    show!("f0"); let _ = f0(risk(4u8), (if true { true } else { true }));
    show!("f0"); let _ = f0((if false { let mut v2: i32 = 1; 1u8 } else { 8u8 }), false);
    show!("f0"); let _ = f0(risk(0u8), ((0usize) == (5usize)));
    show!("f0"); let _ = f0((D(2)).get(), !false);
    show!("f1"); let _ = f1(p(6usize), (7 == 7), true);
    show!("f1"); let _ = f1((if true { 4usize } else { show!(3u8); let mut v3: u8 = 4u8; 3usize }), true, true);
    show!("f1"); let _ = f1(((6usize + 4usize) % 60), false, true);
    show!("f1"); let _ = f1((if false { 3usize } else { let _ = P { a: D(3), b: 3, c: D(13) }; 6usize }), true, true);
    show!("f2"); let _ = f2(once(|| true));
    show!("f2"); let _ = f2(once(|| true));
    show!("f2"); let _ = f2(false);
    show!("f2"); let _ = f2((false || true));
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f3"); let _ = f3();
    show!("f4"); let _ = f4(({ let mut v7: Option<E> = Some(E::A(D(3))); P { a: D(1), b: 1, c: D(11) } }), 8u8, P { a: D(3), b: 3, c: D(13) });
    show!("f4"); let _ = f4(P { c: D(4), b: 1u8, a: D(5) }, 4u8, P { a: D(3), b: 3, c: D(13) });
    show!("f4"); let _ = f4((match E::A(D(6)) { E::A(v8) => P { a: D(8), b: 8, c: D(18) }, E::B(v9, v10) if v10 => P { a: D(7), b: 7, c: D(17) }, _ => P { a: D(8), b: 8, c: D(18) } }), 1u8, P { a: D(5), b: 5, c: D(15) });
    show!("f4"); let _ = f4(P { a: D(8), b: 8, c: D(18) }, pick(true, 8u8, 2u8), P { a: D(6), b: 6, c: D(16) });
    show!("f5"); let _ = f5(pick(false, "", "yy"), E::B(1, false));
    show!("f5"); let _ = f5((if true { "" } else { "" }), E::B(1, false));
    show!("f5"); let _ = f5(p(""), ({ let v19: P = P { a: D(7), b: 7, c: D(17) }; E::A(D(0)) }));
    show!("f5"); let _ = f5(p("x"), (match E::B(1, false) { E::A(v20) => E::A(D(3)), E::B(v21, v22) if v22 => E::A(D(3)), _ => E::C }));
}

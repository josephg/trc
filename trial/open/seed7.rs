// dropfuzz --unwind, seed 7 (python3 trial/fuzz.py unwind 1 7). The first difference, a panic in f1 behind `m528 m30 528`: rustc and today's
// reader go on with `27 0 30 28`, the new one with `0 30 28 27`. The same values, another order; 27 is field `y` of the first
// parameter of f1, 0 and 28 are parts of its field `x`. Cause not found.
unsafe extern "C" { fn putchar(c: i32) -> i32; }
static mut EV: i32 = 0; fn ch(c: i32) { unsafe { putchar(c); if EV > 0 && (c < 48 || c > 57) { EV -= 1; if EV == 0 { std::panic::resume_unwind(Box::new(c)); } } } }
fn num(n: i32) { if n >= 10 { num(n / 10); } ch(48 + n % 10); }
fn say(n: i32) { ch(46); num(n); ch(32); }
static mut SEED: u32 = 0;
fn c() -> bool { unsafe { SEED = SEED.wrapping_mul(1103515245).wrapping_add(12345); SEED >> 16 & 1 == 1 } }
struct D(i32);
impl Drop for D { fn drop(&mut self) { num(self.0); ch(32); } }
struct P { a: D, b: D }
struct G<T> { x: T, n: i32, y: D }
struct O { d: D, e: P }
impl Drop for O { fn drop(&mut self) { ch(79); num(self.d.0); ch(32); self.e.a = mk(900); } }
struct H<T> { t: T }
impl<T> Drop for H<T> { fn drop(&mut self) { ch(72); ch(32); } }
enum E { A(D), B(P, i32), C }
enum Opt<T> { None, Some(T) }
trait Val { fn v(&self) -> i32; fn me(self) -> Self where Self: Sized; fn eat(self) where Self: Sized { ch(101); } }
impl Val for D { fn v(&self) -> i32 { self.0 } fn me(self) -> D { self } }
impl Val for P { fn v(&self) -> i32 { self.a.0 + self.b.0 } fn me(self) -> P { P { b: self.b, a: self.a } } }
impl Val for (D, P) { fn v(&self) -> i32 { self.0.v() + self.1.v() } fn me(self) -> (D, P) { let (a, b) = self; (a, b) } }
impl<T: Val> Val for G<T> { fn v(&self) -> i32 { self.x.v() + self.n } fn me(self) -> G<T> { if self.n > 50 { return G { n: 1, ..self }; } self } }
impl Val for O { fn v(&self) -> i32 { self.d.0 } fn me(self) -> O { self } fn eat(self) { let _x = &self.e; ch(111); } }
impl<T: Val> Val for H<T> { fn v(&self) -> i32 { self.t.v() } fn me(self) -> H<T> { self } }
impl Val for E { fn v(&self) -> i32 { match self { E::A(d) => d.0, E::B(p, n) => p.v() + *n, E::C => 0 } } fn me(self) -> E { match self { E::A(d) => E::A(d), x => x } } }
impl<T: Val> Val for Opt<T> { fn v(&self) -> i32 { match self { Opt::Some(x) => x.v(), _ => 7 } } fn me(self) -> Opt<T> { if let Opt::Some(x) = self { Opt::Some(x) } else { Opt::None } } }
impl Val for [D; 2] { fn v(&self) -> i32 { self[0].0 - self[1].0 } fn me(self) -> [D; 2] { self } }
fn mk(n: i32) -> D { ch(109); num(n); ch(32); D(n) }
fn none<T>() -> Opt<T> { Opt::None }
fn id<T>(x: T) -> T { x }
fn sink<T>(_: T) { ch(115); }
fn fst<T, U>(a: T, _b: U) -> T { let z = [0u8; 1]; let _z = z[unsafe { if EV > 0 { EV -= 1; (EV == 0) as usize } else { 0 } }]; ch(102); a }
fn snd<T, U>(_: T, b: U) -> U { b }
fn either<T>(a: T, b: T) -> T { let z = [0u8; 1]; let _z = z[unsafe { if EV > 0 { EV -= 1; (EV == 0) as usize } else { 0 } }]; if c() { a } else { b } }
fn swap<T>(p: &mut T, x: T) { let z = [0u8; 1]; let _z = z[unsafe { if EV > 0 { EV -= 1; (EV == 0) as usize } else { 0 } }]; *p = x; }
fn call<T, F: FnOnce() -> T>(f: F) -> T { ch(99); f() }
fn call_mut<F: FnMut()>(mut f: F) { f(); f(); }
struct Op<T>(T);
impl<T, U> std::ops::Add<U> for Op<T> { type Output = T; fn add(self, _: U) -> T { ch(43); self.0 } }
impl<T, U> std::ops::Shl<U> for Op<T> { type Output = U; fn shl(self, u: U) -> U { ch(60); u } }
impl<T, U> std::ops::AddAssign<U> for Op<T> { fn add_assign(&mut self, _: U) { ch(61); } }
impl<T, U> std::ops::Index<U> for Op<T> { type Output = T; fn index(&self, _: U) -> &T { ch(35); &self.0 } }
impl<T, U> PartialEq<Op<U>> for Op<T> { fn eq(&self, _: &Op<U>) -> bool { ch(63); c() } }
// Loops that would never end panic, whatever is said of overflow.
fn up(n: i32) -> i32 { if n > 40 { panic!(); } n + 1 }
fn less(n: i32) -> i32 { if n == 0 { panic!(); } n - 1 }
fn look<T: Val>(x: &T) -> i32 { say(x.v()); x.v() }
fn f0(mut v1: D) -> i32 {
    v1.0 += 1;
    say(v1.0);
    if c() { match v1.0 { 3 => ch(33), _ => {} }  } else { { let mut i3 = 0; 'l1: while mk(4).v() < 600 && i3 < 1 { i3 = up(i3); let _ = G { x: v1, n: 5, y: mk(6) }; 'l2: for i7 in 0..3 { v1 = mk(8); let mut v10 = Opt::Some(mk(9)); mk(11); } sink(H { t: P { a: mk(13), b: D(513) } }); v1 = mk(14); } } let mut v17 = { let mut f15 = move || -> D { v1 }; if c() { f15() } else { mk(16) } };  }
    v1 = { let f19: D = call(move || mk(18)); f19 };
    let mut v22 = G { x: P { a: mk(21), b: D(521) }, n: 20, y: D(20) };
    let mut v24: E = E::A(mk(23));
    25
}
fn f1(mut v26: G<(D, P)>, mut v29: E) -> G<P> {
    let G { x: P { b: mut v32, .. }, y: mut v33, .. } = G { x: v26.x.1, n: 31, y: v26.y };
    sink(E::A(id(v26.x.0)));
    G { x: id(P { a: mk(36), b: D(536) }), ..G { x: P { a: mk(38), b: D(538) }, n: 37, y: mk(39) } }
}
fn f2(mut v40: P) -> E {
    let mut v55: [D; 2] = ({ let mut i42 = 0; loop { i42 = up(i42); let mut v46 = ({ let mut v43: D = v40.b; H { t: P { a: mk(45), b: D(545) } } }); if ((fst(G { x: (D(48), P { a: mk(548), b: D(0) }), n: 47, y: D(47) }, H { t: P { a: D(49), b: D(2) } })).v() > 25) { let mut v52 = [mk(51), D(3)]; v46 = v46;  } if i42 > 1 { break [mk(53), D(3)]; } v40 = P { a: mk(54), b: D(554) }; } });
    v40.a.0 += 1;
    v40.a;
    let mut v57 = P { a: mk(56), b: D(556) };
    let mut v59 = (D(58), P { a: mk(558), b: D(0) });
    v59.0 = mk(60);
    E::A(mk(61))
}
fn f3(mut v62: P) -> E {
    v62.a = mk(64);
    { let mut i65 = 0; 'l4: while mk(66).v() < 600 && i65 < 3 { i65 = up(i65); let mut v67: Opt<D>; } }
    let mut v76: E = (Op((match ((v62.a, P { a: mk(69), b: D(569) })) { mut v70 => none::<D>(), mut v72 => { Opt::Some(mk(74)) } })) << E::A(mk(75)));
    let mut v78 = P { a: mk(77), b: D(577) };
    match v62.b.0 { 3 => ch(33), _ => {} }
    v76
}
fn main() { let mut n = 1; loop { unsafe { SEED = 0; EV = n; } let r = std::panic::catch_unwind(run); let over = unsafe { let e = EV; EV = 0; e > 0 }; ch(if r.is_ok() { 43 } else { 124 }); ch(10); if over || r.is_ok() { return; } n += 1 + n / 32; } }
fn run() {
    let mut i = 0; while i < 12 { unsafe { SEED = i * 77 + 0; } ch(10); sink(f0(mk(2))); i += 1; }
    let mut i = 0; while i < 12 { unsafe { SEED = i * 77 + 1; } ch(10); sink(f1(G { x: (D(28), P { a: mk(528), b: D(0) }), n: 27, y: D(27) }, E::A(mk(30)))); i += 1; }
    let mut i = 0; while i < 12 { unsafe { SEED = i * 77 + 2; } ch(10); sink(f2(P { a: mk(41), b: D(541) })); i += 1; }
    let mut i = 0; while i < 12 { unsafe { SEED = i * 77 + 3; } ch(10); sink(f3(P { a: mk(63), b: D(563) })); i += 1; }
    ch(10);
    let _last = (mk(1), 0); let _p = std::panic::resume_unwind(Box::new(0));
}

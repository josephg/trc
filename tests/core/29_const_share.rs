// `&CONST` is one object for ever if the value holds no cell and nothing that needs drop, whatever its type; else each use is a new value.
use std::cell::Cell;
extern "C" { fn putchar(c: i32) -> i32; }
fn p(x: i32) { unsafe { if x < 0 { putchar(45); } let u = x.unsigned_abs(); if u > 9 { putchar(48 + (u / 10 % 10) as i32); } putchar(48 + (u % 10) as i32); putchar(10); } }
struct D(i32); impl Drop for D { fn drop(&mut self) { p(-self.0); } }
struct W(u8, Option<Cell<u8>>);
struct Both { c: Option<Cell<i32>>, d: Option<D> }
enum E { A(Cell<i32>), B(i32), C(D), F([Option<Cell<i32>>; 3]) }
const N: Option<Cell<i32>> = None; const V: W = W(7, None); const S: Option<Cell<i32>> = Some(Cell::new(1));
const ND: Option<D> = None; const SD: Option<D> = Some(D(3)); const EB: E = E::B(8); const EA: E = E::A(Cell::new(20)); const EC: E = E::C(D(4)); const EF: E = E::F([const { None }; 3]);
const BN: Both = Both { c: None, d: None }; const BD: Both = Both { c: None, d: Some(D(5)) }; const BC: Both = Both { c: Some(Cell::new(30)), d: None }; const BB: Both = Both { c: Some(Cell::new(40)), d: Some(D(6)) };
const T2: (Option<D>, u8, Option<Cell<u8>>) = (None, 9, None);
fn f() -> &'static Option<Cell<i32>> { &N } fn g() -> &'static W { &V } fn h() -> &'static Option<D> { &ND } fn i() -> &'static E { &EB } fn j() -> &'static E { &EF } fn k() -> &'static Both { &BN }
fn l() -> &'static (Option<D>, u8, Option<Cell<u8>>) { &T2 } fn m() -> &'static u8 { &V.0 } fn n() -> &'static Option<Cell<u8>> { &V.1 } fn o() -> &'static [Option<Cell<i32>>; 2] { &[N, N] } fn q() -> &'static (Option<Cell<i32>>, i32) { &(N, 5) }
struct G<T>(T); impl<T> G<T> { const NO: Option<Cell<T>> = None; const ND: Option<T> = None; const PAIR: (Option<Cell<T>>, u32) = (None, 11); fn a() -> &'static Option<Cell<T>> { &Self::NO } fn b() -> &'static Option<T> { &Self::ND } fn c() -> &'static (Option<Cell<T>>, u32) { &Self::PAIR }
    const TWO: (u8, (Option<T>, [Option<Cell<T>>; 2])) = (1, (None, [None, None])); fn d() -> &'static Option<T> { &Self::TWO.1.0 } fn e() -> &'static Option<Cell<T>> { &Self::TWO.1.1[1] } fn f() -> &'static Option<T> { if let Some(_) = Self::TWO.1.0.as_ref() { p(98); } let r = &mut Self::TWO.1.0; *r = None; &(Self::TWO.1).0 } }
trait K: Sized { const C: Option<Self>; const X: Cell<i32>; fn go() -> bool { let r = &Self::C; Self::X.set(5); p(Self::X.get()); let x = &Self::X; x.set(6); p(x.get()); r.is_some() } fn two() -> i32; }
impl K for D { fn two() -> i32 { let r = &<H<D> as Pair>::P.0; r.as_ref().map_or(0, |d| d.0) } const C: Option<D> = Some(D(12)); const X: Cell<i32> = Cell::new(13); } impl K for u8 { fn two() -> i32 { H::<D>::sum() } const C: Option<u8> = None; const X: Cell<i32> = Cell::new(14); }
struct H<T>(T); trait Pair { const P: (Option<D>, Option<D>); } impl<T> Pair for H<T> { const P: (Option<D>, Option<D>) = (Some(D(16)), Some(D(17))); }
impl<T> H<T> { const Q: (Option<D>, Option<Cell<T>>, Option<D>) = (Some(D(18)), None, None); fn sum() -> i32 { let r = &Self::Q.0; p(56); let x = Self::Q.0; p(57); drop(x); let m = &mut Self::Q.2; *m = Some(D(19)); p(58); r.as_ref().map_or(0, |d| d.0) } }
fn dirt(n: u32) -> u32 { let a = [n; 64]; let mut s = 0u32; for x in a { s = s.wrapping_add(x); } s }
fn val(e: &E) -> i32 { match e { E::A(c) => { c.set(c.get() + 1); c.get() } E::B(x) => *x, E::C(d) => d.0, E::F(a) => a[2].is_none() as i32 } }
fn main() {
    let all = (f(), g(), h(), i(), j(), k(), l(), m(), n()); let (o, q) = (o(), q()); let (a, b, c) = (G::<u16>::a(), G::<D>::b(), G::<D>::c()); let c2 = G::<Cell<D>>::b(); let d = (G::<D>::d(), G::<D>::e(), G::<D>::f(), G::<u8>::d(), G::<u8>::e()); dirt(0xffff_ffff);
    p(all.0.is_none() as i32); p(all.1.0 as i32); p(all.2.is_none() as i32); p(val(all.3)); p(val(all.4)); p(all.5.c.is_none() as i32 + all.5.d.is_none() as i32); p(all.6.1 as i32); p(*all.7 as i32); p(all.8.is_none() as i32);
    p(o[1].is_none() as i32); p(q.1); p(a.is_none() as i32); p(b.is_none() as i32); p(c.1 as i32); p(c2.is_none() as i32); p(d.0.is_none() as i32 + d.1.is_none() as i32 + d.2.is_none() as i32 + d.3.is_none() as i32 + d.4.is_none() as i32);
    p(std::ptr::eq(f(), f()) as i32);
    for _ in 0..3 { let r = &S; if let Some(c) = r { c.set(c.get() + 1); p(c.get()); } if let Some(c) = &S { c.set(c.get() + 5); p(c.get()); } if let Some(c) = S.as_ref() { p(c.replace(9)); } }
    for _ in 0..2 { let r = &SD; p(r.is_some() as i32); { let _x = &EC; p(50); } p(val(&EA)); p(val(&EC)); p(51); }
    for _ in 0..2 { let (x, y, z) = (&BD, &BC, &BB); p(x.d.is_some() as i32); if let Some(c) = &y.c { c.set(c.get() + 1); p(c.get()); } if let Some(c) = &z.c { c.set(c.get() + 1); p(c.get()); } }
    p(<D as K>::go() as i32); p(<D as K>::go() as i32); p(<u8 as K>::go() as i32); p(<u8 as K>::go() as i32);
    p(<D as K>::two()); p(<u8 as K>::two());
    for _ in 0..2 { let c = const { &Some(3) }; p(c.is_some() as i32); let d = &const { Cell::new(2) }; d.set(d.get() + 1); p(d.get()); }
    let r = &mut ND; *r = Some(D(15)); p(52); let r = &mut N; *r = Some(Cell::new(1)); p(N.is_none() as i32);
    let x = SD; p(53); drop(x); let y = ND; p(y.is_none() as i32); let z = N; z.is_none(); SD; ND; let _ = SD; p(54); p(BB.d.is_some() as i32); p(55);
}

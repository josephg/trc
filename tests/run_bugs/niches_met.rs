// Niches where later features meet them: `offset_of!`, promotion by value (`ceval::holds`), `if let` guards, `let else`, `#[default]`, labelled blocks.
#![allow(warnings)]
use std::cell::Cell;
use std::mem::{align_of, offset_of, size_of};
extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: u64) { if n >= 10 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: u64) { num(n); unsafe { putchar(32); } }
fn nl() { unsafe { putchar(10); } }

// Fields in order of layout: the fields' own places are what `offset_of!` must say.
struct S { a: u8, b: Option<bool>, c: u32, d: Option<&'static u8>, e: u16, f: (u8, u64, Option<char>) }
struct G<T, U> { a: u8, t: T, u: Option<U>, b: u16 }
struct W<T>(u8, T, G<T, bool>);
#[repr(C)] struct R { a: u8, b: Option<char>, c: Option<bool>, d: u64 }
#[repr(packed)] struct K { a: u8, b: Option<char>, c: u64 }
#[repr(align(16))] struct A(u8, u64);
macro_rules! at { ($t:ty, $v:expr, $($f:tt)+) => {{ let v = &$v; let o = (&raw const v.$($f)+) as usize - v as *const $t as usize; assert!(o == offset_of!($t, $($f)+)); p(1); }} }
const O: usize = offset_of!(S, f.2);
const fn og<T, U>() -> usize { offset_of!(G<T, U>, u) }
struct H<T, U>(T, U);
impl<T, U> H<T, U> { const AT: usize = offset_of!(G<T, U>, t); }
static B: u8 = 7;
fn s() -> S { S { a: 1, b: None, c: 2, d: Some(&B), e: 3, f: (4, 5, None) } }
fn offsets() {
    at!(S, s(), a); at!(S, s(), b); at!(S, s(), c); at!(S, s(), d); at!(S, s(), e); at!(S, s(), f); at!(S, s(), f.0); at!(S, s(), f.1); at!(S, s(), f.2);
    at!(G<u8, bool>, G { a: 1, t: 2u8, u: Some(true), b: 3 }, u); at!(G<u64, char>, G { a: 1, t: 2u64, u: Some('a'), b: 3 }, u); at!(G<u64, char>, G { a: 1, t: 2u64, u: Some('a'), b: 3 }, b);
    at!(W<u16>, W(1, 2u16, G { a: 1, t: 2, u: None, b: 3 }), 2.u); at!(W<u64>, W(1, 2u64, G { a: 1, t: 2, u: None, b: 3 }), 1); at!(W<u64>, W(1, 2u64, G { a: 1, t: 2, u: None, b: 3 }), 2.t);
    at!(R, R { a: 1, b: None, c: None, d: 1 }, b); at!(R, R { a: 1, b: None, c: None, d: 1 }, c); at!(K, K { a: 1, b: None, c: 1 }, c); at!(A, A(1, 2), 1);
    at!((u8, Option<u32>, bool), (1u8, Some(2u32), true), 1);
    p((offset_of!(R, b) + offset_of!(R, c) * 10 + offset_of!(R, d) * 1000) as u64); p((offset_of!(K, b) + offset_of!(K, c) * 10) as u64);
    let v = s(); p((O == (&raw const v.f.2) as usize - &raw const v as usize) as u64);
    let g = G { a: 1, t: 2u32, u: Some(true), b: 3 }; let b = &raw const g as usize;
    p((og::<u32, bool>() == (&raw const g.u) as usize - b) as u64); p((H::<u32, bool>::AT == (&raw const g.t) as usize - b) as u64);
    nl();
}

// What is `'static` depends on the variant that the value has.
struct D(u32); impl Drop for D { fn drop(&mut self) { p(self.0 as u64); } }
enum E { A(&'static u8), B(Cell<u8>), C, F(bool, D) }
enum N { X(bool), Y(Cell<u8>), Z }
type OC = Option<Cell<Option<bool>>>;
type OO = Option<Option<Option<Cell<bool>>>>;
const NC: OC = None; const NOO: OO = Some(None); const EA: E = E::A(&3); const EC: E = E::C; const NX: N = N::X(true); const NZ: N = N::Z;
const ARR: [Option<Cell<bool>>; 3] = [None, None, None];
trait T: Sized { const V: Option<Self>; }
impl T for Cell<bool> { const V: Option<Self> = None; } impl T for D { const V: Option<Self> = None; } impl T for u8 { const V: Option<Self> = Some(9); }
fn it<X: T>(f: fn(&Option<X>) -> u64) -> u64 { let r = &X::V; f(r) }
fn holds() {
    let a: &'static OC = &NC; let b: &'static OO = &NOO; let c: &'static E = &EA; let d: &'static E = &EC; let e: &'static N = &NX; let f: &'static N = &NZ; let g: &'static [Option<Cell<bool>>; 3] = &ARR;
    p(a.is_none() as u64); p(matches!(b, Some(None)) as u64); p(if let E::A(x) = c { **x as u64 } else { 0 }); p(matches!(d, E::C) as u64); p(matches!(e, N::X(true)) as u64); p(matches!(f, N::Z) as u64); p(g.iter().filter(|x| x.is_none()).count() as u64);
    p(it::<Cell<bool>>(|x| x.is_none() as u64)); p(it::<D>(|x| x.is_none() as u64)); p(it::<u8>(|x| x.unwrap() as u64));
    const SOME: Option<Cell<Option<bool>>> = Some(Cell::new(None));
    for i in 0..2 { let r = &SOME; if let Some(c) = r { p(c.get().is_none() as u64); c.set(Some(true)); p(c.get().is_some() as u64); } }
    nl();
}

#[derive(Clone, Copy, PartialEq)] enum V { A(bool, u32), B(u16), C }
fn guards(v: V, w: Option<V>) -> u64 {
    match v {
        V::A(b, n) if b && n == 2 => 1,
        V::A(..) if w == Some(V::C) => 2,
        V::B(n) if matches!(w, Some(V::A(true, _))) => 3 + n as u64,
        V::C if w.is_none() => 4,
        V::C if matches!(w, Some(V::B(_))) => 5,
        _ => 6,
    }
}
fn other(o: Option<Option<bool>>) -> u64 { let Some(Some(b)) = o else { return match o { None => 1, _ => 2 } }; 10 + b as u64 }
fn labelled(v: Option<V>) -> Option<Option<bool>> { 'a: { let Some(v) = v else { break 'a None }; let r = 'b: { if let V::A(b, 3) = v { break 'b Some(b); } if let V::C = v { break 'a Some(None); } None }; Some(r) } }
fn chains() {
    let y = 5; let vs = [V::A(true, 0), V::A(false, 0), V::A(true, 2), V::A(false, 7), V::B(4), V::B(10), V::C];
    for v in vs { for w in vs { p(guards(v, Some(w))); } p(guards(v, None)); } nl();
    p(other(None)); p(other(Some(None))); p(other(Some(Some(false)))); p(other(Some(Some(true))));
    for v in vs { match labelled(Some(v)) { None => p(0), Some(None) => p(1), Some(Some(b)) => p(2 + b as u64) } } p(labelled(None).is_none() as u64); p((labelled(Some(V::A(true, 3))) == Some(Some(true))) as u64);
    nl();
}

#[derive(Default, PartialEq, Clone)] enum Df { A(bool, u32), B(u16), #[default] C }
#[derive(Default, PartialEq)] enum Dg<T> { A(T), #[default] B, C }
#[derive(Default, PartialEq)] enum Dw { X(Option<&'static u8>), Y, #[default] Z }
#[derive(Default)] struct Ds { a: Df, b: Option<Df>, c: Dg<bool>, d: Dg<Df>, e: Dw, f: Option<Dw>, g: (Dg<u8>, Option<Dg<u64>>) }
fn defaults() {
    let d = Ds::default();
    p((d.a == Df::C) as u64); p(d.b.is_none() as u64); p((d.c == Dg::B) as u64); p((d.d == Dg::B) as u64); p((d.e == Dw::Z) as u64); p(d.f.is_none() as u64); p((d.g.0 == Dg::B) as u64); p(d.g.1.is_none() as u64);
    p((Some(Df::default()) != None) as u64); p((Some(Dg::<Dg<bool>>::default()) == Some(Dg::B)) as u64); p(size_of::<Dg<Dg<bool>>>() as u64); p(size_of::<Option<Dw>>() as u64 / size_of::<usize>() as u64); p(size_of::<Ds>() as u64 % align_of::<Ds>() as u64); nl();
}
fn main() { offsets(); holds(); chains(); defaults(); }

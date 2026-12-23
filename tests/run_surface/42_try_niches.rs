#![feature(try_blocks, specialization)]
#![allow(incomplete_features)]
// `?` and `try` with enums that have no tag of their own, and specialization with such types, `str`, slices and fn pointers.
use std::cell::Cell;
enum Never {}
#[inline(never)] fn ch(n: u32) -> Option<char> { if n == 0 { None } else { Some('A') } }
fn inc(x: u32) -> u32 { x + 1 }
#[inline(never)] fn r(x: &u32, n: u32) -> Option<&u32> { if n == 0 { None } else { Some(x) } }
#[inline(never)] fn f(n: u32) -> Option<fn(u32) -> u32> { if n == 0 { None } else { Some(inc) } }
#[inline(never)] fn nv(n: u32) -> Result<u32, Never> { Ok(n) }
#[inline(never)] fn ne(n: u32) -> Result<Never, u32> { Err(n) }
#[inline(never)] fn s(n: usize) -> Option<&'static str> { ["ab", "cde"].get(n).copied() }
fn q1(n: u32) -> Option<u32> { let x = 5; let y = r(&x, n)?; Some(*y + f(n)?(1)) }
fn q2<'a>(x: &'a u32, n: u32) -> Option<&'a u32> { let y = r(x, n)?; f(n)?; Some(y) }
fn q3(n: u32) -> Option<fn(u32) -> u32> { let g = f(n)?; Some(g) }
fn q4(n: u32) -> Result<u32, Never> { Ok(nv(n)? + nv(1)?) }
fn q5(n: u32) -> Result<bool, u32> { match ne(n)? {} }
fn q6(n: usize) -> Option<(&'static str, u8)> { let a = s(n)?; Some((a, a.len() as u8)) }
struct D<'a>(&'a Cell<u32>, &'a u32); impl Drop for D<'_> { fn drop(&mut self) { self.0.set(self.0.get() * 10 + *self.1); } }
fn q8<'a>(c: &'a Cell<u32>, x: &'a u32, n: u32) -> Option<D<'a>> { let d = D(c, x); r(x, n)?; Some(d) }
fn g<T: Copy>(o: Option<T>) -> Option<(T, T)> { let t: Option<T> = try { o? }; let a = t?; Some((a, a)) }
fn tries(n: u32) {
    let x = 7;
    let a: Option<&u32> = try { let y = r(&x, n)?; y }; assert!(a.is_some() == (n != 0) && a.map_or(0, |y| *y) == if n == 0 { 0 } else { 7 });
    let b: Option<fn(u32) -> u32> = try { f(n)? }; assert!(match b { Some(g) => g(1) == 2 && n != 0, None => n == 0 });
    let c: Result<u32, Never> = try { nv(n)? + 1 }; assert!(match c { Ok(c) => c == n + 1, Err(e) => match e {} });
    let d: Option<Option<&u32>> = try { let y = r(&x, n); y? ; y }; assert!(d.is_some() == (n != 0));
    let e: Option<bool> = try { r(&x, n)? == &7 }; assert!(e == if n == 0 { None } else { Some(true) });
    let h: Option<&str> = try { s(n as usize)? }; assert!(h.is_some() == (n < 2) && h.map_or(0, |h| h.len()) == [2, 3, 0][n as usize]);
    let c = Cell::new(0); { let v: Option<D> = try { let d = D(&c, &x); r(&x, n)?; d }; assert!(v.is_some() == (n != 0)); c.set(c.get() + 1); } assert!(c.get() == if n == 0 { 8 } else { 17 });
    let i: Option<char> = try { ch(n)? }; assert!(i == if n == 0 { None } else { Some('A') });
}
// Specialization.
trait K { fn k(&self) -> u32; const O: Option<&'static u32>; const B: Option<bool>; type N; fn size() -> usize { std::mem::size_of::<Option<Self::N>>() } }
impl<T: ?Sized> K for T { default fn k(&self) -> u32 { 1 } default const O: Option<&'static u32> = None; default const B: Option<bool> = Some(true); default type N = u32; }
impl K for str { fn k(&self) -> u32 { 100 + self.len() as u32 } const O: Option<&'static u32> = Some(&3); type N = &'static str; }
impl<T> K for [T] { default fn k(&self) -> u32 { 200 + self.len() as u32 } default const B: Option<bool> = None; default type N = bool; default const O: Option<&'static u32> = None; }
impl K for [u8] { fn k(&self) -> u32 { 300 + self.len() as u32 } }
impl<'a, T: ?Sized> K for &'a T { default fn k(&self) -> u32 { 1000 + (**self).k() } type N = &'a T; const O: Option<&'static u32> = T::O; }
impl K for fn(u32) -> u32 { fn k(&self) -> u32 { self(400) } type N = fn(); }
fn any<T: ?Sized>(t: &T) -> (u32, u32, Option<bool>, usize) { (t.k(), T::O.map_or(0, |x| *x), T::B, T::size()) }
trait Eqf { fn e(&self) -> u8; } impl<T> Eqf for T { default fn e(&self) -> u8 { 0 } } impl<T: Copy + PartialEq> Eqf for Option<T> { fn e(&self) -> u8 { match self { Some(x) if *x == *x => 2, _ => 1 } } }
trait Cmp { fn c(&self) -> u8; } impl<T> Cmp for T { default fn c(&self) -> u8 { 0 } } impl<T: PartialEq> Cmp for T { fn c(&self) -> u8 { (*self == *self) as u8 + 1 } }
fn cmp<T>(t: T) -> u8 { t.c() }
fn main() {
    assert!(cmp(inc as fn(u32) -> u32) == 2 && cmp(inc) == 0 && cmp(|x: u32| x) == 0 && cmp(f(1)) == 2 && cmp((inc as fn(u32) -> u32, 1)) == 2 && cmp((inc, 1)) == 0); let h: fn(_) -> _ = inc; assert!(h.c() == 2 && h(1) == 2);
    let x = 7;
    assert!(q1(0).is_none() && q1(1) == Some(7) && q2(&x, 0).is_none() && q2(&x, 1) == Some(&7) && q3(0).is_none() && q3(1).unwrap()(8) == 9);
    assert!(matches!(q4(3), Ok(4)) && q5(4) == Err(4) && q6(1) == Some(("cde", 3)) && q6(2).is_none());
    let c = Cell::new(0); assert!(q8(&c, &x, 0).is_none() && c.get() == 7); assert!(q8(&c, &x, 1).is_some() && c.get() == 77);
    assert!(g(Some(&x)) == Some((&7, &7)) && g::<&u32>(None).is_none() && g(Some(true)) == Some((true, true)) && g(None::<bool>).is_none());
    for n in 0..3 { tries(n); }
    let p = std::mem::size_of::<usize>();
    assert!(any("abc") == (103, 3, Some(true), 2 * p) && any(&[1u8, 2][..]) == (302, 0, None, 1) && any(&['a'][..]) == (201, 0, None, 1) && any(&x) == (1, 0, Some(true), 8));
    assert!(any(&"abc") == (1103, 3, Some(true), 2 * p) && any(&&[1u8][..]) == (1301, 0, Some(true), 2 * p) && any(&(inc as fn(u32) -> u32)) == (401, 0, Some(true), p));
    assert!(Some(inc as fn(u32) -> u32).e() == 2 && None::<&str>.e() == 1 && 3.e() == 0 && Some(Cell::new(1)).e() == 0 && Some('a').e() == 2);
}

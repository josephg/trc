pub trait Y { const X: i32; } pub struct A<'a>(&'a ()); impl<'a> Y for A<'a> { const X: i32 = 10; }
pub trait V<'d> { type T: 'd; const D: Option<Self::T>; } pub struct S<'a>(&'a u8); impl<'d: 'a, 'a> V<'d> for S<'a> { type T = &'d str; const D: Option<&'d str> = None; }
fn f<'a>(x: i32) -> i32 { A::<'a>::X + <A<'a> as Y>::X }
fn h<T: Copy>(n: u8, t: T) -> impl Iterator<Item = T> { let mut l = [t, t, t].into_iter(); if n > 0 { l = h::<T>(n - 1, t); l.next(); } l }
fn k<'d>(s: &S<'_>) -> Option<&'d str> { <S<'_> as V<'d>>::D }
fn main() {}

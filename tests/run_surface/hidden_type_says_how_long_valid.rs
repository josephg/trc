
use std::marker::PhantomData; pub trait Qd { type It<'w, 's>; } pub struct Qi<'w, 's, D: Qd>(&'w u8, &'s D); pub struct Qs<'w, 's, D: Qd, I>(I, &'w u8, &'s D);
fn a() {} impl<'w, 's, D: Qd> Qi<'w, 's, D> { fn si<L: Qd + 'w>(self, f: impl FnOnce(&mut Vec<(L::It<'_, '_>, u8)>)) -> Qs<'w, 's, D, impl Iterator<Item = u8> + 'w> { let v: Vec<u8> = vec![]; Qs(v.into_iter(), self.0, self.1) } pub fn sb<L: Qd + 'w>(self, mut c: impl FnMut(&L::It<'_, '_>, &L::It<'_, '_>) -> bool) -> Qs<'w, 's, D, impl Iterator<Item = u8> + 'w> { self.si::<L>(move |k| { k.sort_by(|(a, _), (b, _)| if c(a, b) { std::cmp::Ordering::Less } else { std::cmp::Ordering::Equal }); }) } }
fn b<'w, T>(x: &'w u8, t: T) -> impl Iterator<Item = u8> + 'w { ib(x, move || drop(t)) } fn ib<'w>(x: &'w u8, f: impl FnOnce()) -> impl Iterator<Item = u8> + 'w { Some(*x).into_iter() }
fn main() {}

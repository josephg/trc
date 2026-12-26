
use std::marker::PhantomData; pub trait Qd { type It<'w, 's>; } pub struct Qi<'w, 's, D: Qd>(&'w u8, &'s D); pub struct Qs<'w, 's, D: Qd, I>(I, &'w u8, &'s D);
fn d<'w, T>(x: &'w u8, t: T) -> Box<dyn Iterator<Item = u8> + 'w> { Box::new(ib(x, move || drop(t))) } fn ib<'w>(x: &'w u8, f: impl FnOnce()) -> impl Iterator<Item = u8> + 'w { Some(*x).into_iter() }
fn main() {}

// E0309

use std::marker::PhantomData; pub trait Qd { type It<'w, 's>; } pub struct Qi<'w, 's, D: Qd>(&'w u8, &'s D); pub struct Qs<'w, 's, D: Qd, I>(I, &'w u8, &'s D);
fn c<'w, T>(x: &'w u8, t: T) -> impl Iterator<Item = T> + 'w { Some(t).into_iter() } //~ ERROR
fn main() {}

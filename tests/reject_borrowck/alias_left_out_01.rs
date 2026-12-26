// lifetime
use std::fmt::Debug; pub struct Id;
pub trait Dt { type V<'a>: Clone; type D<'a>: Clone; } pub struct Ctx<'a, D: Dt>(D::D<'a>, &'a u8); type Cv<'a, D, T = <D as Dt>::V<'a>> = (Ctx<'a, D>, T); type Vx<'a, T> = Box<dyn Iterator<Item = T> + 'a>;
pub type Rp<D> = for<'a> fn(Cv<'a, D>) -> Vx<'a, <D as Dt>::V<'a>>; pub struct Na<D: Dt> { r: Rp<D> }  pub fn run<'a, D: Dt>(n: &'a Na<D>, c: Cv<'a, D>) -> Vx<'a, D::V<'a>> { (n.r)(c) }
fn i<'a, D: Dt>(n: &'a Na<D>, c: Ctx<'a, D>, v: D::V<'a>) -> Option<D::V<'static>> { run(n, (c, v)).next() } //~ ERROR
fn main() {}


use std::rc::Rc; pub trait Vt: Clone {} pub trait Dt: 'static { type V<'a>: Clone; } pub struct Li<T>(Option<Rc<T>>); pub struct Ex<'a, V>(&'a u8, V); pub struct Cx<'a, D: Dt + ?Sized>(D::V<'a>); type Bi<'a, T> = Box<dyn Iterator<Item = T> + 'a>; pub type Vx<'a, T, V = T> = Bi<'a, Result<T, Ex<'a, V>>>; pub type Cv<'a, D, T = <D as Dt>::V<'a>> = (Cx<'a, D>, T); type Cvp<'a, D> = Cv<'a, D, (<D as Dt>::V<'a>, Li<<D as Dt>::V<'a>>)>; type Vp<'a, V> = Vx<'a, (V, Li<V>), V>; pub type Rp<D> = for<'a> fn(Cv<'a, D>) -> Vx<'a, <D as Dt>::V<'a>>; pub type Pp<D> = for<'a> fn(Cvp<'a, D>) -> Vp<'a, <D as Dt>::V<'a>>; pub type Fi<F> = (&'static str, Box<[u8]>, F); pub struct Na<D: Dt + ?Sized> { run: Rp<D>, pa: Pp<D> } type Rpp<D> = (Rp<D>, Pp<D>); fn paths<D: Dt>((n, a, (run, pa)): Fi<Rpp<D>>) -> Fi<Na<D>> { (n, a, Na { run, pa }) } fn run<D: Dt>((n, a, run): Fi<(Rp<D>, Pp<D>)>) -> Fi<Na<D>> { (n, a, Na { run: run.0, pa: run.1 }) } fn all<D: Dt>() -> Box<[Fi<Rpp<D>>]> { loop {} }
fn a<D: Dt>() -> impl Iterator<Item = Fi<Na<D>>> { all::<D>().into_vec().into_iter().map(paths) }
fn b<D: Dt>() -> impl Iterator<Item = Fi<Na<D>>> { let p = all().into_vec().into_iter().map(paths); all().into_vec().into_iter().map(run).chain(p) }
fn c<D: Dt>() -> impl Iterator<Item = Fi<Na<D>>> { all::<D>().into_vec().into_iter().map(run) }
fn d<D: Dt>(x: Rpp<D>) -> (Rp<D>, Pp<D>) { x }
fn e<D: Dt>(x: Fi<Rpp<D>>) -> Fi<Na<D>> { paths(x) }
fn main() {}

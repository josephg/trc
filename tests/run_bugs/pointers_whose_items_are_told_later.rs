use std::rc::Rc; trait Dt: 'static { type V<'a>: Clone; type D<'a>; } #[derive(Clone)] struct Val(u8); struct K; impl Dt for K { type V<'a> = Val; type D<'a> = &'a u8; }
struct Li<T>(Option<Rc<T>>); struct Exn<'a, V>(&'a u8, V); struct Ctx<'a, D: Dt + ?Sized>(D::D<'a>, Li<D::V<'a>>); type Bx<'a, T> = Box<dyn Iterator<Item = T> + 'a>; type Vx<'a, T, V = T> = Bx<'a, Result<T, Exn<'a, V>>>;
type Cv<'a, D, T = <D as Dt>::V<'a>> = (Ctx<'a, D>, T); type Cvp<'a, D> = Cv<'a, D, (<D as Dt>::V<'a>, Li<<D as Dt>::V<'a>>)>; type Vp<'a, V> = Vx<'a, (V, Li<V>), V>;
type RP<D> = for<'a> fn(Cv<'a, D>) -> Vx<'a, <D as Dt>::V<'a>>; type PP<D> = for<'a> fn(Cvp<'a, D>) -> Vp<'a, <D as Dt>::V<'a>>; type Fi<F> = (&'static str, Box<[u8]>, F); type RPP<D> = (RP<D>, PP<D>);
struct Na<D: Dt + ?Sized> { run: RP<D>, paths: Option<PP<D>> } fn paths<D: Dt>((n, a, (run, p)): Fi<RPP<D>>) -> Fi<Na<D>> { (n, a, Na { run, paths: Some(p) }) }
fn all<D: Dt>() -> Box<[Fi<RPP<D>>]> { Box::new([("x", Box::new([1]), (|cv| Box::new(std::iter::once(Ok(cv.1))), |cv| Box::new(std::iter::once(Ok(cv.1)))))]) }
fn funs<D: Dt>() -> impl Iterator<Item = Fi<Na<D>>> { all::<D>().into_vec().into_iter().map(paths) }
fn base() -> impl Iterator<Item = Fi<Na<K>>> { funs::<K>().chain(funs::<K>()) }
fn main() { for (n, a, f) in base() { let r = (f.run)((Ctx(&3, Li(None)), Val(7))).next().unwrap().ok().unwrap().0; println!("{n} {} {r} {}", a.len(), f.paths.is_some()); } }

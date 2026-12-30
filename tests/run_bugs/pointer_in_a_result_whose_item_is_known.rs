trait Dt: 'static { type V<'a>: Clone; type D<'a>; } #[derive(Clone)] struct Val(u8); struct K; impl Dt for K { type V<'a> = Val; type D<'a> = &'a u8; }
struct Exn<'a, V>(&'a u8, V); struct Ctx<'a, D: Dt + ?Sized>(D::D<'a>, Vec<D::V<'a>>); type Bx<'a, T> = Box<dyn Iterator<Item = T> + 'a>; type Vx<'a, T, V = T> = Bx<'a, Result<T, Exn<'a, V>>>;
type Cv<'a, D, T = <D as Dt>::V<'a>> = (Ctx<'a, D>, T); type RP<D> = for<'a> fn(Cv<'a, D>) -> Vx<'a, <D as Dt>::V<'a>>; type Fi<F> = (&'static str, Box<[u8]>, F);
struct Na<D: Dt + ?Sized> { run: RP<D> } fn run<D: Dt>((n, a, run): Fi<RP<D>>) -> Fi<Na<D>> { (n, a, Na { run }) }
trait Has<'a, V> { fn n(&self) -> u8; } impl<'a> Has<'a, Val> for &'a u8 { fn n(&self) -> u8 { **self } }
fn rd<D: Dt>() -> Box<[Fi<RP<D>>]> where for<'a> D::D<'a>: Has<'a, D::V<'a>> { Box::new([("x", Box::new([1]), |cv| Box::new(std::iter::once(Ok(cv.1)))), ("y", Box::new([1, 2]), |cv| { let _ = cv.0.0.n(); Box::new(std::iter::once(Ok(cv.1))) })]) }
fn one() -> Fi<RP<K>> { ("z", Box::new([1]), |cv| Box::new(std::iter::once(Ok(Val(cv.1.0 + cv.0.0))))) }
fn told() -> Fi<RP<K>> { one() }
fn base() -> impl Iterator<Item = Fi<Na<K>>> { let run = run::<K>; let i = rd::<K>().into_vec().into_iter().map(run); let i = i.chain([run(told())]); i }
fn main() { for (n, a, f) in base() { let r = (f.run)((Ctx(&3, vec![]), Val(7))).next().unwrap().ok().unwrap().0; println!("{n} {} {r}", a.len()); } }

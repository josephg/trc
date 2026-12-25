// Each associated type brings ten more, as with `Dimension` of ndarray 0.17: not all of them may be written down.
trait DimMax<O: Dimension> { type Output: Dimension; }
trait DimAdd<O: Dimension> { type Output: Dimension; }
trait IntoDimension { type Dim: Dimension; }
trait RemoveAxis: Dimension { fn less(&self) -> Self::Smaller; }
trait Dimension: Sized + DimMax<Self, Output = Self> + DimMax<<Self as Dimension>::Smaller, Output = Self>
    + DimMax<<Self as Dimension>::Larger, Output = <Self as Dimension>::Larger>
    + DimAdd<Self> + DimAdd<<Self as Dimension>::Smaller> + DimAdd<<Self as Dimension>::Larger> {
    type Pattern: IntoDimension<Dim = Self>;
    type Smaller: Dimension;
    type Larger: Dimension + RemoveAxis;
    fn n(&self) -> usize;
}
struct Dyn(usize);
impl DimMax<Dyn> for Dyn { type Output = Dyn; }
impl DimAdd<Dyn> for Dyn { type Output = Dyn; }
impl IntoDimension for usize { type Dim = Dyn; }
impl Dimension for Dyn { type Pattern = usize; type Smaller = Dyn; type Larger = Dyn; fn n(&self) -> usize { self.0 } }
impl RemoveAxis for Dyn { fn less(&self) -> Dyn { Dyn(self.0 - 1) } }
fn f<D: Dimension>(d: &D, e: &D::Larger, s: &<D::Larger as Dimension>::Smaller) -> usize { d.n() + e.less().n() * 10 + s.n() * 100 }
fn g<D: Dimension, E: Dimension + DimMax<D>>(d: &D, m: &<E as DimMax<D>>::Output) -> usize { d.n() + m.n() }
fn main() { println!("{} {}", f(&Dyn(1), &Dyn(3), &Dyn(3)), g::<Dyn, Dyn>(&Dyn(4), &Dyn(5))); }

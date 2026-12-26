// Which type `T` is in `impl<T, ..> Mul<..> for Row<L>` is said by a bound on `N`, which another bound after that one
// tells, for the signature of `mul` and in the body of who multiplies (faer).
use std::ops::Mul;

pub trait Conjugate {
    type Canonical;
    fn canonical(&self) -> Self::Canonical;
}
pub trait Real: Conjugate<Canonical = Self> + Clone + Mul<Output = Self> {}
impl Conjugate for f64 {
    type Canonical = f64;
    fn canonical(&self) -> f64 {
        *self
    }
}
impl Real for f64 {}

pub trait Reborrow<'a, _Outlives = &'a Self> {
    type Target;
    fn reborrow(&'a self) -> Self::Target;
}
pub struct Ref<'a, N>(&'a N);
impl<'a, N> Reborrow<'a> for Ref<'_, N> {
    type Target = Ref<'a, N>;
    fn reborrow(&'a self) -> Ref<'a, N> {
        Ref(self.0)
    }
}

pub struct Row<L>(L);
pub struct Col<R>(R);
impl<T, N, M, L, R> Mul<Col<R>> for Row<L>
where
    T: Mul<Output = T>,
    N: Conjugate<Canonical = T>,
    M: Conjugate<Canonical = T>,
    L: for<'a> Reborrow<'a, Target = Ref<'a, N>>,
    R: for<'a> Reborrow<'a, Target = Ref<'a, M>>,
{
    type Output = T;
    fn mul(self, other: Col<R>) -> T {
        let (a, b) = (self.0.reborrow(), other.0.reborrow());
        a.0.canonical() * b.0.canonical()
    }
}
impl<L> Mul<f64> for Row<L> {
    type Output = Row<L>;
    fn mul(self, _: f64) -> Row<L> {
        self
    }
}

fn scaled<T: Real>(a: &T, b: &T) -> T {
    let product = Row(Ref(a)) * Col(Ref(b));
    let twice = product * (Row(Ref(a)) * Col(Ref(b)));
    twice * a.clone()
}

fn main() {
    println!("{}", scaled(&2.0, &3.5));
}

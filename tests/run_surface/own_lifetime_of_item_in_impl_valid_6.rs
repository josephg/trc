pub trait Df { type F<'a> where Self: 'a; type E; fn af(&self) -> Result<Option<Self::F<'_>>, Self::E>; } macro_rules! ra { ([$($t:ty)*] $b:tt) => { $(impl<T: Df + ?Sized> Df for $t $b)* } } macro_rules! rb { ($t:ty, $b:tt) => { impl<T: Df + ?Sized> Df for $t $b } }
fn f() {} impl<T: Df + ?Sized> Df for &T { type F<'a> = T::F<'a> where Self: 'a; type E = T::E; fn af(&self) -> Result<Option<<Self as Df>::F<'_>>, Self::E> { T::af(self) } }
fn main() {}

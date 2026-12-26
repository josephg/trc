pub type Res<T, E = String> = Result<T, E>; pub trait Df { type F<'a> where Self: 'a; type E; fn af(&self) -> Res<Option<Self::F<'_>>, Self::E>; } macro_rules! ra { ([$($t:ty)*] $b:tt) => { $(impl<T: Df + ?Sized> Df for $t $b)* } } pub struct Un<T>(T);
fn a() {} ra! { [&T] { type F<'a> = T::F<'a> where Self: 'a; type E = T::E; fn af(&self) -> Res<Option<Self::F<'_>>, Self::E> { <T>::af(self) } } }
fn f<'x, T: Df>(x: &'x T, y: Res<Option<<&'x T as Df>::F<'x>>>) -> Option<<&'x T as Df>::F<'x>> where &'x T: Df { y.unwrap() }
fn main() {}

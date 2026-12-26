pub type Res<T, E = String> = Result<T, E>; pub trait Df { type F<'a> where Self: 'a; type E; fn af(&self) -> Res<Option<Self::F<'_>>, Self::E>; } macro_rules! ra { ([$($t:ty)*] $b:tt) => { $(impl<T: Df + ?Sized> Df for $t $b)* } } pub struct Un<T>(T);
fn d() {} impl<'q, T: Df + ?Sized> Df for &'q T { type F<'a> = T::F<'a> where Self: 'a; type E = T::E; fn af<'x>(&'x self) -> Res<Option<<&'q T as Df>::F<'x>>, Self::E> { T::af(self) } }
fn main() {}

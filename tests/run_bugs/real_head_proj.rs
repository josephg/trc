trait Off<S = Self> { fn off(&self, o: &S) -> usize; }
trait St: Off<<Self as St>::Ck> { type Ck: Off + Clone; fn ck(&self) -> Self::Ck; }
#[derive(Clone)] struct Ck<T, S>(T, std::marker::PhantomData<S>);
impl<'a, T: Clone> Off for &'a [T] { fn off(&self, o: &Self) -> usize { self.len() - o.len() } }
impl<'a, T: Clone> Off<<&'a [T] as St>::Ck> for &'a [T] { fn off(&self, o: &<&'a [T] as St>::Ck) -> usize { self.ck().off(o) } }
impl<I: St + Off> Off for Ck<I, I> where I: Off { fn off(&self, o: &Self) -> usize { Off::<I>::off(&self.0, &o.0) } }
impl<'a, T: Clone> St for &'a [T] { type Ck = Ck<Self, Self>; fn ck(&self) -> Self::Ck { Ck(*self, std::marker::PhantomData) } }
fn main() { let a = [1, 2, 3]; let c = (&a[1..]).ck(); println!("{}", Off::off(&&a[..], &c)); }

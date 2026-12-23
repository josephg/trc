// Impls told apart by an associated type in their header.
trait Of<R = Self> { fn off(&self, s: &R) -> usize; } trait St: Of<<Self as St>::C> { type T; type C: Of + Clone; fn cp(&self) -> Self::C; }
#[derive(Clone)] struct Ck<T, S>(T, std::marker::PhantomData<S>); impl<I: Of, S> Of for Ck<I, S> { fn off(&self, s: &Self) -> usize { self.0.off(&s.0) } }
impl<'a, T: Clone> St for &'a [T] { type T = T; type C = Ck<&'a [T], &'a [T]>; fn cp(&self) -> Self::C { Ck(self, std::marker::PhantomData) } }
impl<T> Of for &[T] { fn off(&self, s: &Self) -> usize { self.len() - s.len() } }
impl<'a, T: Clone> Of<<&'a [T] as St>::C> for &'a [T] { fn off(&self, o: &<&'a [T] as St>::C) -> usize { self.cp().off(o) } }
fn main() { let a = [1, 2, 3]; println!("{}", (&a[..]).off(&(&a[1..]).cp())); }

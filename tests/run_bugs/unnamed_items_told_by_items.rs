trait Con<I> {} trait CS { type Item; fn drive<C>(self, c: C) -> impl Iterator<Item = C> where C: Con<Self::Item>; } struct A<T>(T); struct B<T>(A<T>);
impl<T> CS for A<T> { type Item = T; fn drive<C>(self, c: C) -> impl Iterator<Item = C> where C: Con<Self::Item> { Some(c).into_iter() } }
impl<T> CS for B<T> { type Item = T; fn drive<C>(self, c: C) -> impl Iterator<Item = C> where C: Con<Self::Item> { self.0.drive(c).map(|x| x) } }
fn main() {}

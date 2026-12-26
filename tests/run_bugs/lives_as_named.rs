// `Iter<'a, T::Elem>` in a signature says that what `T::Elem` is lives for `'a`: here `L`, by a bound (linfa).
trait Targets {
    type Elem;
    fn targets(&self) -> &[Self::Elem];
}
struct Iter<'a, L>(&'a [L]);
impl<'a, L> Iter<'a, L> {
    fn new(targets: &'a [L]) -> Iter<'a, L> {
        Iter(targets)
    }
}
struct Dataset<T>(T);
impl<'a, L, T: Targets<Elem = L>> Dataset<T> {
    fn sample_iter(&'a self) -> Iter<'a, T::Elem> {
        Iter::new(self.0.targets())
    }
}
struct Bytes(Vec<u8>);
impl Targets for Bytes {
    type Elem = u8;
    fn targets(&self) -> &[u8] {
        &self.0
    }
}
fn main() {
    println!("{:?}", Dataset(Bytes(vec![1, 2])).sample_iter().0);
}
impl<'a, L, T: Targets<Elem = Vec<L>>> Dataset<T> {
    fn iter_of_lists(&'a self) -> Iter<'a, T::Elem> {
        Iter::new(self.0.targets())
    }
}
fn parts<'a, L, T: Targets<Elem = L>>(from: &'a T, _: &'a [T::Elem]) -> Iter<'a, L> {
    Iter::new(from.targets())
}

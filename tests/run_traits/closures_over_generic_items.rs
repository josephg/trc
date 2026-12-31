// What a closure gets is told by an associated type with a lifetime, of an impl whose own type is still open.
trait Iter {
    type Item<'a> where Self: 'a;
    fn next<'a>(&'a mut self) -> Option<Self::Item<'a>>;
    fn each<F>(mut self, mut f: F) where Self: Sized, F: for<'a> FnMut(Self::Item<'a>) {
        while let Some(item) = self.next() { f(item); }
    }
}
struct W<T>(Vec<T>, usize);
impl<T> Iter for W<T> {
    type Item<'a> = &'a mut [T] where T: 'a;
    fn next<'a>(&'a mut self) -> Option<&'a mut [T]> { self.1 += 1; self.0.get_mut(self.1 - 1..self.1 + 1) }
}
fn main() {
    W(vec![1, 2, 3], 0).each(|slice| println!("{:?}", slice));
}

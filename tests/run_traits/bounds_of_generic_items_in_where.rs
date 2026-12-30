// What the `where` of a trait says of a generic associated type for any lifetime holds of that type wherever the trait does.
use std::fmt::Debug;
trait Lends
where
    for<'a> Self::Item<'a>: Debug,
    for<'a, 'b> <Self::Item<'a> as Inner>::Of<'b>: Debug,
{
    type Item<'a>: Inner
    where
        Self: 'a;
    fn next<'a>(&'a mut self) -> Option<Self::Item<'a>>;
}
trait Inner {
    type Of<'b>;
    fn of<'b>(&self, n: &'b u8) -> Self::Of<'b>;
}
impl Inner for &mut [u8] {
    type Of<'b> = (usize, &'b u8);
    fn of<'b>(&self, n: &'b u8) -> (usize, &'b u8) {
        (self.len(), n)
    }
}
struct Windows(Vec<u8>, usize);
impl Lends for Windows {
    type Item<'a> = &'a mut [u8];
    fn next<'a>(&'a mut self) -> Option<&'a mut [u8]> {
        self.1 += 1;
        self.0.get_mut(self.1 - 1..self.1 + 1)
    }
}
fn show<L: Lends>(mut l: L) {
    while let Some(item) = l.next() {
        println!("{:?} {:?}", item, item.of(&7));
    }
}
fn main() {
    show(Windows(vec![1, 2, 3], 0));
}

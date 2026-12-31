// What an impl's fn asks of lifetimes may follow from the types of its own parameters: `&'b T` below stands for
// `Self::Item<'b>`, which only makes sense if `Self: 'b`, so also `S: 'b`.
use std::collections::HashSet;
use std::hash::{BuildHasher, Hash};
trait Seq<'p, T> {
    type Item<'a>: Copy
    where
        Self: 'a;
    fn first(&self) -> Option<Self::Item<'_>>;
    fn own<'b>(item: Self::Item<'b>) -> T
    where
        'p: 'b;
}
impl<'p, T: Clone + Eq + Hash, S: BuildHasher> Seq<'p, T> for HashSet<T, S> {
    type Item<'a>
        = &'a T
    where
        Self: 'a;
    fn first(&self) -> Option<Self::Item<'_>> {
        self.iter().next()
    }
    fn own<'b>(item: Self::Item<'b>) -> T
    where
        'p: 'b,
        S: 'b,
    {
        item.clone()
    }
}
fn main() {
    let all: HashSet<u8> = [7].into();
    let it = <HashSet<u8> as Seq<'static, u8>>::first(&all).unwrap();
    println!("{}", <HashSet<u8> as Seq<'static, u8>>::own(it));
}

// Constants in the bounds of traits call what impls with parameters and bounds have, and find a type through an alias.
use std::fmt::Debug;
trait Shape<const N: usize> {
    fn size(&self) -> usize {
        N
    }
}
struct Square;
impl Shape<6> for Square {}
impl Shape<8> for Square {}
struct Pair<A, B>(A, B);
type Bytes<const N: usize> = [u8; N];
trait Early: Shape<{ Pair::<u8, i8>::sum(2, 4) }> {}
impl Early for Square {}
trait Marked: Copy {
    type Out: Debug;
}
impl Marked for u8 {
    type Out = u16;
}
impl<A: Marked, B: Debug + Copy> Pair<A, B>
{
    const fn sum(a: usize, b: usize) -> usize {
        a + b
    }
}
impl<A: ?Sized> Pair<u8, Box<A>> {
    const EIGHT: usize = 8;
}
impl<'a, T: 'a> Pair<&'a T, T> {
    const fn six() -> usize {
        6
    }
}
impl Pair<Bytes<{ 1 + 1 }>, u8> {
    const fn eight() -> usize {
        8
    }
}
fn early<T: Early>(t: T) -> usize {
    t.size()
}
trait Holder<T: Shape<{ Pair::<u8, Box<str>>::EIGHT }>> {
    type Item: Shape<{ Pair::<&'static u8, u8>::six() }>;
    fn item(&self, t: T) -> (Self::Item, usize) where Self::Item: Default;
}
impl Default for Square { fn default() -> Self { Square } }
impl Holder<Square> for u8 {
    type Item = Square;
    fn item(&self, t: Square) -> (Square, usize) {
        (Square, Shape::<8>::size(&t))
    }
}
fn held<H: Holder<Square>>(h: H) -> usize where H::Item: Default {
    let (item, n) = h.item(Square);
    item.size() * 10 + n
}
fn main() {
    println!("{} {} {}", early(Square), held(1u8), Pair::<Bytes<2>, u8>::eight());
}

struct S<T>(T);
impl<T> S<T> {
    const fn twice(n: usize) -> usize {
        n * 2
    }
}
struct Width<const N: usize>;
impl<const N: usize> Width<N> {
    const DOUBLE: usize = N * 2;
    const fn plus(self, n: usize) -> usize {
        N + n
    }
}
trait Shape<const N: usize> {
    fn size(&self) -> usize {
        N
    }
}
struct Square;
impl Shape<6> for Square {}
impl Shape<8> for Square {}
fn six<T: Shape<{ S::<u8>::twice(3) }>>(t: T) -> usize {
    t.size()
}
trait Holder {
    type Item: Shape<{ Width::<4>::DOUBLE }>;
    fn item(&self) -> Self::Item;
}
struct Box1;
impl Holder for Box1 {
    type Item = Square;
    fn item(&self) -> Square {
        Square
    }
}
fn eight<H: Holder>(h: H) -> usize {
    h.item().size()
}
fn plus<T: Shape<{ Width::<4>.plus(2) }>>(t: T) -> usize {
    t.size()
}
struct Of<T: Shape<{ S::<u16>::twice(4) }>>(T);
fn main() {
    println!("{} {} {}", six(Square), eight(Box1), plus(Square));
    println!("{}", std::mem::size_of_val(&Of(Square)));
}

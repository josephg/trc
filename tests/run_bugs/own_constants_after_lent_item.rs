// The type of `lend` notes the lifetimes in it, up to `Item`. The list of `Row` further down has nothing to do with that.
trait Grid {
    type Row<const N: usize>: Width;
}
trait Width {
    fn width() -> usize;
}
struct Cells<const N: usize>;
impl<const N: usize> Width for Cells<N> {
    fn width() -> usize {
        N
    }
}
struct Board;
impl Grid for Board {
    type Row<const N: usize> = Cells<N>;
}
fn first<I: IntoIterator>(l: I, lend: for<'a> fn(&'a <I as IntoIterator>::Item) -> &'a I::Item) -> Option<I::Item>
where
    I::Item: Clone,
{
    l.into_iter().next().map(|x| lend(&x).clone())
}
fn main() {
    let lend: for<'a> fn(&'a <Vec<u8> as IntoIterator>::Item) -> &'a u8 = |x| x;
    let width = <Board as Grid>::Row::<3>::width();
    println!("{:?} {width}", first(vec![7], lend));
}

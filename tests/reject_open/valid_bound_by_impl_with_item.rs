// The bound of the impl is on an associated type, which is not known when the bound of the trait needs it.
trait Shape<const N: usize> {}
trait Named {
    type Out;
}
impl Named for u8 {
    type Out = u16;
}
struct Of<T>(T);
impl<T: Named> Of<T>
where
    T::Out: Copy,
{
    const fn eight() -> usize {
        8
    }
}
trait Early: Shape<{ Of::<u8>::eight() }> {}
fn main() {}

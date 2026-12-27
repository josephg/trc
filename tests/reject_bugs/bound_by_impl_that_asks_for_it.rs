struct S<T>(T);
impl<T: Early> S<T> {
    const fn three() -> usize {
        3
    }
}
trait Shape<const N: usize> {}
impl<const N: usize> Shape<N> for u8 {}
impl Early for u8 {}
trait Early: Shape<{ S::<u8>::three() }> {} //~ ERROR
fn main() {}

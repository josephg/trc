struct S<T>(T);
impl<T> S<T> {
    const fn three() -> usize {
        3
    }
}
trait Shape<const N: usize> {}
struct Square;
impl Shape<4> for Square {}
trait Early: Shape<{ S::<u8>::three() }> {}
impl Early for Square {} //~ ERROR
fn main() {}

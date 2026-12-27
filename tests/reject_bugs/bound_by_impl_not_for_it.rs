struct S<T>(T);
impl<T: Copy> S<T> {
    const fn three() -> usize {
        3
    }
}
trait Shape<const N: usize> {}
trait Early: Shape<{ S::<String>::three() }> {} //~ ERROR
fn main() {}

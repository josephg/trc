// The header of the impl has a constant itself, so it is not read when the bound of the trait needs it.
trait Shape<const N: usize> {}
struct Pair<A, B>(A, B);
impl Pair<[u8; 1 + 1], u8> {
    const fn eight() -> usize {
        8
    }
}
trait Early: Shape<{ Pair::<[u8; 2], u8>::eight() }> {}
fn main() {}

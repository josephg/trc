// E0716
// What is made of a constant is no constant.
struct Pair<T>(T);
impl<T> Pair<T> {
    const ONE: Option<usize> = None;
    fn f(n: Option<usize>) -> bool {
        let x: &Option<usize>;
        x = &(Self::ONE.or(n)); //~ ERROR
        x.is_some()
    }
}
fn main() { Pair::<u8>::f(None); }

// The parameter of an impl that only the trait gets is a constant, too.
trait Bar<const N: usize> {
    fn bar() -> usize {
        N
    }
    fn more<const M: bool>() -> bool {
        M
    }
}
trait Foo<const N: usize>: Bar<N> {}
impl<const N: usize> Bar<N> for u8 {}
impl<const N: usize> Foo<N> for u8 {}
fn test<T: Foo<N>, const N: usize>() -> usize {
    <T as Bar<N>>::bar()
}
fn main() {
    println!("{} {}", test::<u8, 13>(), <u8 as Bar<7>>::more::<true>());
}

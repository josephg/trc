// E0119
struct N<T>(T); trait Fr<T> { } trait In<T> {} trait Tr<T> { fn n(&self) -> u8 { 1 } } impl<T> Fr<T> for T {} impl<T, U: Fr<T>> In<U> for T {} impl<T, U: In<T>> Tr<U> for T {}
impl<T> Fr<[T; 1]> for [N<T>; 1] {} impl<'a, T> Tr<[T; 1]> for [N<T>; 1] {}
fn main() {}

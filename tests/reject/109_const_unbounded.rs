trait A {
    const N: u8;
}
fn f<T>() -> u8 {
    T::N
}
fn main() {}

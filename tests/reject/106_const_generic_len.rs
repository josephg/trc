trait A {
    const N: usize;
}
fn f<T: A>() {
    let x = [0u8; T::N];
}
fn main() {}

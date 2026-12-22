struct N;
fn f<T: Clone>(t: &T) -> T {
    t.clone()
}
fn main() {
    f(&(1u8, N));
}

// E0366: for equal arguments only
struct P<A, B> {
    a: A,
    b: B,
}
impl<T> Drop for P<T, T> {
    fn drop(&mut self) {}
}
fn main() {
    let _p = P { a: 1, b: 2 };
}

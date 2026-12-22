struct P<A, B>(A, B);
impl<T> P<T, u8> {
    fn f(&self) {}
}
impl P<u16, u8> {
    fn f(&self) {}
}
fn main() {}

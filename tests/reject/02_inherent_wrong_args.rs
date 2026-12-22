struct P<A, B>(A, B);
impl P<u16, u8> {
    fn f(&self) {}
}
impl P<u8, u8> {
    fn f(&self) {}
}
fn main() {
    P(true, 1u8).f();
}

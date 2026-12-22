trait A {
    fn f(&self) {}
}
struct W<T>(T);
impl<T> A for W<T>
where
    W<W<T>>: A,
{
}
fn main() {
    W(1u8).f();
}

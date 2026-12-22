trait A {
    fn f(&self) -> u32;
}
struct S;
struct R;
impl A for S {
    fn f(&self) -> u32 {
        1
    }
}
struct W<T>(T);
impl<T: A> W<T> {
    fn go(&self) {}
}
fn main() {
    W(R).go();
}

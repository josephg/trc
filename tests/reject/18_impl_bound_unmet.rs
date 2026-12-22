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
impl<T: A> A for W<T> {
    fn f(&self) -> u32 {
        self.0.f()
    }
}
fn main() {
    W(W(R)).f();
}

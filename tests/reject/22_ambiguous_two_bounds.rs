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
trait B {
    fn f(&self) -> u32;
}
fn g<T: A + B>(t: T) {
    t.f();
}
fn main() {}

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
trait B {}
fn g<T: B>(t: T) -> u32 {
    t.f()
}
fn main() {}

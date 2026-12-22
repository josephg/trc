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
impl B for S {
    fn f(&self) -> u32 {
        2
    }
}
fn main() {
    S.f();
}

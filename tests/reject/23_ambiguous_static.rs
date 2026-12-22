trait A {
    fn f();
}
trait B {
    fn f();
}
struct S;
impl A for S {
    fn f() {}
}
impl B for S {
    fn f() {}
}
fn main() {
    S::f();
}

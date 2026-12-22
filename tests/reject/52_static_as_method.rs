trait A {
    fn f() {}
}
struct S;
impl A for S {}
fn main() {
    S.f();
}

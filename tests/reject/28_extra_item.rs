trait A {
    fn f(&self);
}
struct S;
impl A for S {
    fn f(&self) {}
    fn g(&self) {}
}
fn main() {}

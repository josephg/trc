trait A {
    fn f(&self);
    fn g(&self);
}
struct S;
impl A for S {
    fn f(&self) {}
}
fn main() {}

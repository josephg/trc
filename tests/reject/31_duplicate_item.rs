trait A {
    fn f(&self);
}
struct S;
impl A for S {
    fn f(&self) {}
    fn f(&self) {}
}
fn main() {}

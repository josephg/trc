trait A {
    fn f(&self);
}
struct S;
impl A for S {
    fn f(s: &S) {}
}
fn main() {}

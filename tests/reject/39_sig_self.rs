trait A {
    fn f(&self);
}
struct S;
impl A for S {
    fn f(&mut self) {}
}
fn main() {}

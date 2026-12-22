trait A {
    fn f<T>(&self, t: T);
}
struct S;
impl A for S {
    fn f(&self, t: u8) {}
}
fn main() {}

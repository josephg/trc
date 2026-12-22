trait B {}
trait A {
    fn f<T>(&self, t: T);
}
struct S;
impl A for S {
    fn f<T: B>(&self, t: T) {}
}
fn main() {}
